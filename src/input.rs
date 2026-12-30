use smithay::{
    backend::input::{
	AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent,
	KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent
    }, 
    input::{ 
	keyboard::FilterResult, 
	pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface, 
    utils::SERIAL_COUNTER,
};

use crate::state::Tessera; 

impl Tessera { 
    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
	match event {
	    InputEvent::Keyboard {event, ..} => {
		let serial = SERIAL_COUNTER.next_serial(); 
		let time = Event::time(&event);
		self.seat.get_keyboard().unwrap().input::<(), _>(
		    self,
		    event.key_code(), 
		    event.state(), 
		    serial,
		    time, 
		    |_, _, _| FilterResult::Forward, 
		);
	    }
	    InputEvent::PointerMotion { .. } => {}
	    InputEvent::PointerMotionAbsolute { event, .. } => {
		let output = self.space.outputs().next().unwrap();
		let output_geo = self.space.output_geometry(output).unwrap();
		let pos = event.position_transformed(output_geo.size) + output_geo.loc.to_f64();
		let serial = SERIAL_COUNTER.next_serial();
		let pointer = self.seat.get_pointer().unwrap();
		let under = self.surface_under(pos);
		
		pointer.motion (
		    self,
		    under, 
		    &MotionEvent {
			location: pos, 
			serial, 
			time: event.time(),
		    },
		);
		pointer.frame(self);
	    }
	    InputEvent::PointerButton { event, .. } => {
		let pointer = self.seat.get_pointer().unwrap();
		let keyboard = self.seat.get_keyboard().unwrap();
		let serial = SERIAL_COUNTER.next_serial();
		let button = event.button_code();
		let button_state = event.state();
		if ButtonState::Pressed == button_state && !pointer.is_grabbed() {
		    if let Some((window, _loc)) = self
			.space
			.element_under(pointer.current_location())
			.map(|(w, l)| (w.clone(), l)) 
		    {
			self.space.raise_element(&window, true);
			keyboard.set_focus(
			    self, 
			    Some(window.toplevel().unwrap().wl_surface().clone()),
			    serial, 
			);
			self.space.elements().for_each(|window| {
			    window.toplevel().unwrap().send_pending_configure();
			});
		    } else {
			self.space.elements().for_each(|window| {
			    window.set_activated(false);
			    window.toplevel().unwrap().send_pending_configure();
			});
			keyboard.set_focus(self, Option::<WlSurface>::None, serial);
		    }
		};
		pointer.button(
		    self, 
		    &ButtonEvent {
			button, 
			state: button_state, 
			serial, 
			time: event.time() 
		    },
		);
		pointer.frame(self);
	    }
	    InputEvent::PointerAxis { event, .. } => {

	    }
	    _ => {}
	
	}
    }
}
