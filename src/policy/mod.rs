pub mod hardcoded;

use crate::params::Params;
use smithay::utils::{Logical, Rectangle};
use smithay::input::keyboard::Keysym;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub u64);

#[derive(Debug)]
pub enum Event {
    WindowCreated {id: WindowId},
    WindowClosed {id: WindowId},
    OutputResized {area: Rectangle<i32, Logical>},
    Key { keysym: Keysym},
}

#[derive(Debug)]
pub enum Command {
    SetGeometry { id: WindowId, geo:Rectangle<i32, Logical>},
    Focus {id: WindowId},
    Spawn {cmd: String},
    Close {id: WindowId}
}

pub trait Policy {
    fn handle(&mut self, event:&Event, params: &Params) -> Vec<Command>;
}
