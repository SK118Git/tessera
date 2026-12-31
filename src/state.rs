use std::{ffi::OsString, sync::Arc};
use std::collections::HashMap;
use smithay::utils::SERIAL_COUNTER;
use smithay::{  
    desktop::{PopupManager, Space, Window, WindowSurfaceType}, input::{Seat, SeatState}, reexports::{
	calloop::{EventLoop, Interest, LoopSignal, Mode, PostAction, generic::Generic}, wayland_server::{
	    Display, DisplayHandle, 
	    backend::{ClientData, ClientId, DisconnectReason},
	    protocol::wl_surface::WlSurface,
	}, winit::window,
    }, utils::{Logical, Point}, wayland::{
	compositor::{CompositorClientState, CompositorState}, fixes::FixesState, output::OutputManagerState, selection::data_device::DataDeviceState, shell::xdg::XdgShellState, shm::ShmState, socket::ListeningSocketSource, 
    },
};

use crate::policy::hardcoded::HardcodedPolicy;
use crate::policy::{Command, Event, WindowId, Policy};
use crate::params::Params;


pub struct Tessera {
    pub start_time: std::time::Instant, 
    pub socket_name: OsString, 
    pub display_handle: DisplayHandle, 
    
    pub space: Space<Window>,
    pub loop_signal: LoopSignal,
    
    // Smithay State 
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState, 
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Tessera>,
    pub data_device_state: DataDeviceState, 
    pub popups: PopupManager, 

    pub seat: Seat<Self>,

    pub windows: HashMap<WindowId, Window>,
    pub next_window_id: u64, 
    pub params: Params, 
    pub policy: Box<dyn Policy>
}

impl Tessera {
    pub fn new(event_loop: &mut EventLoop<Self>, display: Display<Self>) -> Self {
	let start_time = std::time::Instant::now();
	
	let dh = display.handle();
	
        // Here we initialize implementations of some wayland protocols
        // Some of them require us to implement traits on the Smallvil state,
        // you can find those implementations in the `crate::handlers` module

        // Initialize protocols needed for displaying windows
	let compositor_state = CompositorState::new::<Self>(&dh);
	let xdg_shell_state = XdgShellState::new::<Self>(&dh);
	let shm_state = ShmState::new::<Self>(&dh, vec![]);
	let popups = PopupManager::default();
	
	let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);
	
	//  Data device is responsible for clipboard and drag-and-drop
	let data_device_state = DataDeviceState::new::<Self>(&dh);
	
	// A seat is a group of keyboards, pointer and touch devices.
        // A seat typically has a pointer and maintains a keyboard focus and a pointer focus.
	let mut seat_state = SeatState::new();
	let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "winit"); // TODO should be a var?
	
	// Notify clients that we have a keyboard, for the sake of the example we assume that keyboard is always present.
        // You may want to track keyboard hot-plug in real compositor.
	seat.add_keyboard(Default::default(), 200, 25).unwrap();
	seat.add_pointer();
	seat.add_touch();
	
	
	// A space represents a two-dimensional plane. Windows and Outputs can be mapped onto it.
        //
        // Windows get a position and stacking order through mapping.
        // Outputs become views of a part of the Space and can be rendered via Space::render_output.
	let space = Space::default();

	// Setup a wayland socket that will be used to accept clients
	let socket_name = Self::init_wayland_listener(display, event_loop);

	// Get the loop signal, used to stop the event loop
	let loop_signal = event_loop.get_signal();

	let windows = HashMap::new();
	let next_window_id = 0;
	let params = Params::default();
	let policy:Box<dyn Policy> = Box::new(HardcodedPolicy::default());

	Self {
	    start_time,
	    socket_name,
	    display_handle:dh,
	    space,
	    loop_signal,
	    compositor_state,
	    xdg_shell_state,
	    shm_state,
	    output_manager_state,
	    seat_state,
	    data_device_state,
	    popups,
	    seat, 
	    windows, 
	    next_window_id, 
	    params, 
	    policy,
	}
    }
    
    fn init_wayland_listener(display: Display<Tessera>, event_loop: &mut EventLoop<Self>) -> OsString {
	// Creates a new listening socket, automatically choosing the next available `wayland` socket name.
	let listening_socket = ListeningSocketSource::new_auto().unwrap();
	
	// Get the name of the listening socket.
        // Clients will connect to this socket.
	let socket_name = listening_socket.socket_name().to_os_string();

	let loop_handle = event_loop.handle();
	
	loop_handle
	    .insert_source(listening_socket, move |client_stream, _, state| {
		// Inside the callback, you should insert the client into the display.
                //
                // You may also associate some data with the client when inserting the client.
		state
		    .display_handle
		    .insert_client(client_stream, Arc::new(ClientState::default()))
		    .unwrap();
	    }).expect("Failed to init the wayland event source.");
	
	
	        	
       // You also need to add the display itself to the event loop, so that client events will be processed by wayland-server.
	loop_handle
	    .insert_source(
		Generic::new(display, Interest::READ, Mode::Level), 
		|_, display, state| {
		    // Safety: we don't drop the display
		    unsafe {
			display.get_mut().dispatch_clients(state).unwrap();
		    }
		    Ok(PostAction::Continue)
		},
		).unwrap(); 
	socket_name 
    }
    
    pub fn surface_under(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
	self.space.element_under(pos).and_then(|(window, location)| {
	    window 
		.surface_under(pos - location.to_f64(), WindowSurfaceType::ALL)
		.map(|(s, p)| (s, (p+location).to_f64()))
	})
    }

    pub fn new_window_id(&mut self) -> WindowId {
	self.next_window_id += 1;
	WindowId(self.next_window_id)
    }

    pub fn dispatch(&mut self, event: Event) {
	let cmds = self.policy.handle(&event, &self.params);
	tracing::debug!(?event, ?cmds, "policy");
	self.apply(cmds);
    }

    pub fn apply(&mut self, cmds:Vec<Command>) {
	for cmd in cmds {
	    match cmd {
		Command::SetGeometry {id, geo} => {
		    let Some(window) = self.windows.get(&id).cloned() else {continue};
		    let toplevel = window.toplevel().unwrap();
		    toplevel.with_pending_state(|s| s.size = Some(geo.size));
		    if toplevel.is_initial_configure_sent() {
			toplevel.send_pending_configure();
		    }
		    self.space.map_element(window, geo.loc, false);
		}
		Command::Focus{id} => {
		    let Some(surface) = self.windows.get(&id)
			.map(|w| w.toplevel().unwrap().wl_surface().clone()) else {continue};
		    let keyboard = self.seat.get_keyboard().unwrap();
		    keyboard.set_focus(self, Some(surface), SERIAL_COUNTER.next_serial());
		}
		Command::Spawn { cmd } => {
		    if let Err(e) = std::process::Command::new(&cmd).spawn() {
			tracing::warn!(?e, cmd, "spawn failed");
		    }
		}
		Command::Close { id } => {
		    if let Some(w) = self.windows.get(&id) {
			w.toplevel().unwrap().send_close();
		    }
		}
	    }
	}
    }
}


/// Data associated with a wayland client that connects to Smallvil.
/// One instance of this type per client.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}
impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}
