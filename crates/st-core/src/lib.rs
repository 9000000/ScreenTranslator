pub mod geometry;
pub mod language_codes;
pub mod settings;
pub mod task;
pub mod validator;

pub use geometry::{Point, Rect, Size, corner_at_point};
pub use language_codes::{LanguageBundle, LanguageCodes, LanguageId};
pub use settings::{ProviderConfig, ProxyType, ResultMode, Settings, Substitution};
pub use task::{Generation, Task, TaskArc};
pub use validator::{SettingsValidator, ValidationError};
