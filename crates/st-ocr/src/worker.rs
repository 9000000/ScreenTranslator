use crate::engine::{OcrError, TesseractEngine};
use crate::preprocess::prepare_image;
use st_core::{Generation, LanguageCodes, LanguageId, Size, Task};
use std::collections::HashMap;
use std::path::PathBuf;
use tracing::{debug, warn};

const KEEP_GENERATIONS: u64 = 4;
const MAX_CACHED_ENGINES: usize = 2;
const IDLE_EVICT_SECS: u64 = 60;

/// Stateful OCR worker with LRU engine cache and auto-language scoring.
/// Mirrors `RecognizeWorker` in `src/ocr/recognizerworker.cpp`.
pub struct OcrWorker {
    tessdata_path: PathBuf,
    engines: HashMap<LanguageId, TesseractEngine>,
    last_generations: HashMap<LanguageId, Generation>,
    last_detected_language: Option<LanguageId>,
}

impl OcrWorker {
    pub fn new(tessdata_path: PathBuf) -> Self {
        Self {
            tessdata_path,
            engines: HashMap::new(),
            last_generations: HashMap::new(),
            last_detected_language: None,
        }
    }

    pub fn evict_all(&mut self) {
        if !self.engines.is_empty() {
            debug!("Evicting {} idle Tesseract engine(s) to reclaim RAM", self.engines.len());
            self.engines.clear();
            self.last_generations.clear();
        }
    }

    pub fn reset(&mut self, tessdata_path: PathBuf) {
        if self.tessdata_path == tessdata_path {
            return;
        }
        self.tessdata_path = tessdata_path;
        self.engines.clear();
        self.last_generations.clear();
        self.last_detected_language = None;
    }

    fn ensure_engine(&mut self, language: &str) -> Result<&mut TesseractEngine, OcrError> {
        if !self.engines.contains_key(language) {
            debug!("Creating Tesseract engine for language: {language}");
            let engine = TesseractEngine::new(language, &self.tessdata_path)?;
            self.engines.insert(language.to_string(), engine);
        }
        Ok(self.engines.get_mut(language).expect("just inserted"))
    }

    fn remove_unused(&mut self, current: Generation) {
        let stale: Vec<LanguageId> = self
            .last_generations
            .iter()
            .filter(|(_, &gen)| current > gen && current - gen >= KEEP_GENERATIONS)
            .map(|(k, _)| k.clone())
            .collect();

        for key in stale {
            self.engines.remove(&key);
            self.last_generations.remove(&key);
            debug!("Evicted stale OCR engine: {key}");
        }

        while self.engines.len() > MAX_CACHED_ENGINES && !self.last_generations.is_empty() {
            if let Some(oldest_key) = self
                .last_generations
                .iter()
                .min_by_key(|(_, &gen)| gen)
                .map(|(k, _)| k.clone())
            {
                self.engines.remove(&oldest_key);
                self.last_generations.remove(&oldest_key);
                debug!("Evicted oldest OCR engine over cache limit: {oldest_key}");
            } else {
                break;
            }
        }
    }

    pub fn process_task(&mut self, mut task: Task, dpi: f64) -> Task {
        let Some(captured) = task.captured.clone() else {
            task.error = "No captured image".to_string();
            return task;
        };

        task.detected_language.clear();

        if LanguageCodes::is_auto(&task.source_language) {
            let mut candidates = TesseractEngine::available_language_ids(&self.tessdata_path);
            if candidates.is_empty() {
                task.error =
                    OcrError::NoLanguagesInstalled(self.tessdata_path.display().to_string())
                        .to_string();
                return task;
            }

            if let Some(ref last_lang) = self.last_detected_language {
                if let Some(pos) = candidates.iter().position(|x| x == last_lang) {
                    let lang = candidates.remove(pos);
                    candidates.insert(0, lang);
                }
            }

            let prepared = prepare_image(&captured, dpi);
            let img_size = Size::new(captured.width() as i32, captured.height() as i32);

            let mut best_text = String::new();
            let mut best_lang = String::new();
            let mut best_score = -1.0f64;
            let mut last_init_error = String::new();

            for lang_id in candidates {
                let rec_res = {
                    let engine = match self.ensure_engine(&lang_id) {
                        Ok(e) => e,
                        Err(e) => {
                            warn!("Auto OCR init failed for {lang_id}: {e}");
                            last_init_error = e.to_string();
                            continue;
                        }
                    };
                    engine.recognize_prepared(&prepared)
                };

                self.last_generations
                    .insert(lang_id.clone(), task.generation);

                let Ok((text, conf)) = rec_res else {
                    continue;
                };

                let score =
                    LanguageCodes::score_recognized_text(&text, &lang_id, conf, Some(img_size));
                debug!("Auto OCR candidate {lang_id}: conf={conf}, score={score:.2}");

                if score > best_score {
                    best_score = score;
                    best_text = text;
                    best_lang = lang_id;
                }
            }

            if best_text.is_empty() {
                task.error = if last_init_error.is_empty() {
                    OcrError::EmptyResult.to_string()
                } else {
                    last_init_error
                };
            } else {
                task.recognized = best_text;
                task.detected_language = best_lang.clone();
                self.last_detected_language = Some(best_lang);
            }

            self.remove_unused(task.generation);
            return task;
        }

        let source_lang = task.source_language.clone();
        match self.ensure_engine(&source_lang) {
            Ok(engine) => match engine.recognize_image(&captured, dpi) {
                Ok((text, _conf)) => {
                    task.recognized = text;
                    if !source_lang.contains('+') {
                        task.detected_language = source_lang.clone();
                    }
                }
                Err(e) => {
                    task.error = e.to_string();
                }
            },
            Err(e) => {
                task.error = e.to_string();
            }
        }

        self.last_generations.insert(source_lang, task.generation);
        self.remove_unused(task.generation);
        task
    }
}

/// Handle for communicating with a dedicated background OCR thread.
pub struct OcrHandle {
    tx: std::sync::mpsc::Sender<OcrCommand>,
}

enum OcrCommand {
    Reset(PathBuf),
    Recognize {
        task: Task,
        dpi: f64,
        reply: std::sync::mpsc::Sender<Task>,
    },
}

impl OcrHandle {
    pub fn spawn(tessdata_path: PathBuf) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<OcrCommand>();
        std::thread::Builder::new()
            .name("st-ocr-worker".into())
            .spawn(move || {
                let mut worker = OcrWorker::new(tessdata_path);
                loop {
                    match rx.recv_timeout(std::time::Duration::from_secs(IDLE_EVICT_SECS)) {
                        Ok(OcrCommand::Reset(path)) => worker.reset(path),
                        Ok(OcrCommand::Recognize { task, dpi, reply }) => {
                            let done = worker.process_task(task, dpi);
                            let _ = reply.send(done);
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            worker.evict_all();
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .expect("spawn st-ocr-worker thread");
        Self { tx }
    }

    pub fn reset(&self, tessdata_path: PathBuf) {
        let _ = self.tx.send(OcrCommand::Reset(tessdata_path));
    }

    pub fn recognize(&self, task: Task, dpi: f64) -> Task {
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        if self
            .tx
            .send(OcrCommand::Recognize {
                task: task.clone(),
                dpi,
                reply: reply_tx,
            })
            .is_err()
        {
            let mut failed = task;
            failed.error = "OCR worker thread stopped".to_string();
            return failed;
        }
        reply_rx.recv().unwrap_or_else(|_| {
            let mut failed = Task::default();
            failed.error = "OCR worker dropped response".to_string();
            failed
        })
    }
}
