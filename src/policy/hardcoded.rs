/*

0                                              1000
┌──────────────────────────────────────────────────┐ 0
│ ┌───────────────────────┐ ┌──────────────────────┐ │
│ │                       │ │  stack 0             │ │
│ │                       │ │  (504, 8)  488×288   │ │
│ │       master          │ └──────────────────────┘ │
│ │    (8, 8)  488×584    │ ┌──────────────────────┐ │
│ │                       │ │  stack 1             │ │
│ │                       │ │  (504, 304) 488×288  │ │
│ └───────────────────────┘ └──────────────────────┘ │
└──────────────────────────────────────────────────┘ 600
   ↑ 8px gap everywhere: edges and between windows

4 windows                    6 windows
┌──────────┬─────────┐       ┌──────────┬─────────┐
│          │ stack 0 │       │          │ stack 0 │
│          ├─────────┤       │          ├─────────┤
│  master  │ stack 1 │       │  master  │ stack 1 │
│          ├─────────┤       │          ├─────────┤
│          │ stack 2 │       │          │   …     │
└──────────┴─────────┘       └──────────┴─────────┘

*/
use super::{Command, Event, Policy, WindowId};
use crate::params::Params;
use smithay::utils::{Logical, Rectangle};
use smithay::input::keyboard::Keysym;

#[derive(Default)]
pub struct HardcodedPolicy {
    order: Vec<WindowId>,
    area: Rectangle<i32, Logical>,
    focused: Option<WindowId>,
}

impl Policy for HardcodedPolicy {
    fn handle(&mut self, event: &Event, p:&Params) -> Vec<Command> {
	match event {
	    Event::WindowCreated { id } => {
		self.order.push(*id);
		let mut cmds = self.layout(p);
		cmds.push(Command::Focus { id: *id });
		cmds
	    }
	    Event::WindowClosed { id } =>{
		self.order.retain(|w| w!=id);
		let mut cmds = self.layout(p);
		if self.focused == Some(*id) {
		    self.focused = self.order.first().copied();
		    if let Some(f) = self.focused {cmds.push(Command::Focus { id: f });}
		}
		cmds
	    }
	    Event::OutputResized { area } => {
		self.area = *area;
		self.layout(p)
	    }
	    Event::Key { keysym } => match *keysym {
		Keysym::t => vec![Command::Spawn {cmd: "kitty".into()}],
		Keysym::q => self.focused.map(|id| vec![Command::Close {id}]).unwrap_or_default(),
		Keysym::j => self.cycle(1),
		Keysym::k => self.cycle(-1),
		_ => vec![]
	    }
	}
    }
}

impl HardcodedPolicy {
    fn layout(&self, p:&Params) -> Vec<Command> {
	let n = self.order.len() as i32;
	if n == 0 {return vec![];}
	let (x, y) = (self.area.loc.x + p.gap, self.area.loc.y + p.gap);
	let (w, h) = (self.area.size.w - 2 * p.gap, self.area.size.h - 2 * p.gap);
	if n == 1 {
	    return vec![Command::SetGeometry { 
		id: self.order[0], 
		geo: Rectangle::new((x,y).into(), (w,h).into()) 
	    }];
	}
	let master_w =  (w - p.gap)/2;
	let stack_x = x + master_w + p.gap;
	let stack_w = w - master_w - p.gap;
	let stack_n = n - 1;
	let stack_h = (h - p.gap * (stack_n - 1)) / stack_n;

	let mut cmds = vec![Command::SetGeometry { id: self.order[0], geo: Rectangle::new((x,y).into(), (master_w, h).into()) }];
	for (i, id) in self.order[1..].iter().enumerate() {
	    let sy = y + i as i32 * (stack_h + p.gap);
	    cmds.push(Command::SetGeometry { id: *id, geo: Rectangle::new((stack_x, sy).into(), (stack_w, stack_h).into()) });
	}
	cmds
    }
    
    fn cycle(&mut self, dir: i32) -> Vec<Command> {
	let n = self.order.len() as i32;
	if n == 0 {return vec![];}
	let cur = self.focused
	    .and_then(|f| self.order.iter().position(|w| *w == f))
	    .unwrap_or(0) as i32;
	let next = self.order[(cur+dir).rem_euclid(n) as usize];
	self.focused = Some(next);
	vec![Command::Focus {id: next}]
	
    }
}
