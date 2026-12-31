#[derive(Clone, Copy, Debug)]
pub enum ModKey {Alt, Super}

pub struct Params {
    pub gap: i32,
    pub mod_key: ModKey
}

impl Default for Params {
    fn default() -> Self {
	Self {gap: 8, mod_key:ModKey::Super}
    }
}
