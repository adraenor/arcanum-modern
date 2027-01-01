pub use worlded_renaissance_v2::assets;
pub mod native;
pub mod operations {
    include!(concat!(env!("OUT_DIR"), "/operations.rs"));
}
pub mod compiler;
pub mod project;
pub mod ui;
