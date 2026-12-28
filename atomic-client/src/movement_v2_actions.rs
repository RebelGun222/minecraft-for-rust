//! V2 action routing. Legacy movement and the one-shot candidate API keep
//! their exact old call path. This owns the live streamed-world controllers.
use super::{Cell, EPS, HIGH, LOW, Player, World, dry_jump_scalar};
use crate::controls264::ActionSample;
use macroquad::prelude::{Vec3, vec3};
#[path = "../../third_party/horizon-vitals/action_controls.rs"]
mod donor;
use donor::{DryRepeat, FlightTap};
#[path="movement_native_gesture264.rs"]
mod native_gesture;
use native_gesture::NativeGesture;
use macroquad::miniquad::timed_button::Batch as NativeButtonBatch;
use macroquad::miniquad::timed_vertical::Frame as VerticalFrame;
const TICK: f64 = 0.05;
const MAX_CONTINUOUS: f32 = 2.;
#[derive(Default)]
struct Clock {
    remainder: f64,
    tick: u64,
}
impl Clock {
    fn slice(&mut self, remaining: &mut f64) -> (f32, bool) {
        let s = remaining.min((TICK - self.remainder).max(0.));
        *remaining = (*remaining - s).max(0.);
        self.remainder += s;
        let tick = self.remainder + 1e-8 >= TICK;
        if tick {
            self.remainder = (self.remainder - TICK).max(0.);
            self.tick = self.tick.wrapping_add(1);
        }
        (s as f32, tick)
    }
    fn advance(&mut self, dt: f32) {
        let mut t = f64::from(dt);
        while t > 0. {
            self.slice(&mut t);
        }
    }
}
#[derive(Default)]
struct Dry {
    clock: Clock,
    repeat: DryRepeat,
    pressed: bool,
    powered: bool,
    velocity: f64,
    observed: bool,
    jumped: bool,
}
#[derive(Default)]
struct Flight {
    clock: Clock,
    tap: FlightTap,
    edges: u8,
    // Read-only native QA witness, never consulted for movement/toggle.
    sampled_jump_down: bool,
    native: NativeGesture,
}
#[derive(Default)]
pub(super) struct State {
    dry: Dry,
    flight: Flight,
}
impl State {
    pub(super) fn dry_receipt(&self) -> Option<(bool, bool)> {
        self.dry
            .observed
            .then_some((self.dry.powered, self.dry.jumped))
    }
}
fn elapsed(dt: f32) -> Option<f32> {
    (dt.is_finite() && (0. ..=MAX_CONTINUOUS).contains(&dt)).then_some(dt)
}

impl Player {
    /// Menus, focus changes and mode transitions cannot preserve a half
    /// double-tap or a queued held-Jump action. The physical midair velocity
    /// itself is unchanged when a world is paused.
    pub(crate) fn suspend_v2_input(&mut self) {
        self.v2_actions.flight.tap.reset();
        self.v2_actions.flight.edges = 0;
        self.v2_actions.flight.native.clear();
        self.v2_actions.dry.pressed = false;
        self.v2_actions.dry.repeat.release();
    }
    pub(crate) fn set_v2_frame_jump_receipt(&mut self, jumped: bool) {
        self.v2_actions.dry.jumped = jumped;
    }

    pub(crate) fn tick_survival_actions(
        &mut self,
        world: &World,
        dir: Vec3,
        jump: ActionSample,
        dt: f32,
    ) -> u8 {
        if !world.is_streaming() {
            self.tick_ordinary(world, dir, jump.pressed, dt);
            return 0;
        }
        // No ability toggle in ordinary Survival, including previously
        // saved recovery flight. Preserve pose and let the normal sweep land.
        if self.flying {
            self.flying = false;
            self.speed_y = 0.;
            self.v2_actions.dry.powered = false;
        }
        let n = self.tick_v2_dry(world, dir, jump, dt);
        if self.flying {
            self.flying = false;
            self.speed_y = 0.;
        }
        n
    }
    pub(crate) fn v2_jump_in_progress(&self) -> bool {
        self.v2_actions.dry.powered || self.v2_actions.dry.pressed
    }
    pub(crate) fn advance_v2_idle_clock(&mut self, dt: f32) {
        if let Some(dt) = elapsed(dt) {
            self.v2_actions.dry.clock.advance(dt);
        }
    }
    fn tick_v2_dry(&mut self, world: &World, dir: Vec3, jump: ActionSample, dt: f32) -> u8 {
        let Some(dt) = elapsed(dt) else {
            self.suspend_v2_input();
            return 0;
        };
        self.v2_actions.dry.observed = true;
        self.v2_actions.dry.jumped = false;
        self.v2_actions.dry.pressed |= jump.pressed;
        if !jump.down && !jump.pressed {
            self.v2_actions.dry.repeat.release();
        }
        if self.touches_liquid(world) {
            self.v2_actions.dry.powered = false;
            self.v2_actions.dry.repeat.release();
            self.v2_actions.dry.pressed = false;
            self.v2_actions.dry.clock.advance(dt);
            self.tick_ordinary(world, dir, jump.pressed, dt.min(0.1));
            return 0;
        }
        // No powered motion or requested Jump: leave the ordinary horizontal
        // sweep / unpowered ledge-fall path alone, keeping only the input clock.
        if !jump.down && !self.v2_actions.dry.pressed && !self.v2_actions.dry.powered {
            self.v2_actions.dry.clock.advance(dt);
            self.tick_ordinary(world, dir, false, dt.min(0.1));
            return 0;
        }
        let mut remaining = f64::from(dt);
        let mut starts = 0u8;
        let horizontal = vec3(dir.x, 0., dir.z).normalize_or_zero() * 4.5;
        while remaining > 0. {
            let (slice, tick) = self.v2_actions.dry.clock.slice(&mut remaining);
            let grounded = crate::survival_app::dry_grounded(self, world);
            let edge = tick && std::mem::take(&mut self.v2_actions.dry.pressed);
            let started = tick && self.v2_actions.dry.repeat.tick(jump.down || edge, grounded);
            if started {
                self.v2_actions.dry.powered = true;
                self.v2_actions.dry.velocity =
                    dry_jump_scalar::jump_from_ground(f64::from(self.speed_y) * TICK);
            }
            if !self.v2_actions.dry.powered {
                self.tick_inner(
                    world,
                    dir,
                    false,
                    slice,
                    crate::player_profile264::STEP_HEIGHT,
                );
                continue;
            }
            let mut request = horizontal * slice;
            if tick {
                request.y = self.v2_actions.dry.velocity as f32;
            }
            self.speed_y = self.v2_actions.dry.velocity as f32 / TICK as f32;
            let before = self.feet;
            let v_in = self.v2_actions.dry.velocity;
            let moved = self.resolve(world, request, 0.);
            if tick {
                if started && moved.y > 0.001 {
                    starts = starts.saturating_add(1);
                }
                self.v2_actions.dry.velocity =
                    dry_jump_scalar::post_move_velocity(if moved.y != request.y {
                        0.
                    } else {
                        v_in
                    });
                self.speed_y = self.v2_actions.dry.velocity as f32 / TICK as f32;
            }
            Self::clamp_to_resident(world, &mut self.feet, 0.301);
            let landed = tick && moved.y <= 0. && crate::survival_app::dry_grounded(self, world);
            let liquid = self.touches_liquid(world);
            if tick && std::env::var_os("ATOMIC_TEST_DRY_JUMP").is_some() {
                eprintln!(
                    "Atomic dry jump tick: {}",
                    serde_json::json!({
                        "before":before.to_array(),"after":self.feet.to_array(),"requested":request.to_array(),
                        "moved":moved.to_array(),"velocity_in":v_in,"velocity_out":self.v2_actions.dry.velocity,
                        "grounded_before":grounded,"started":started,"landed":landed,"liquid":liquid,
                        "tick":self.v2_actions.dry.clock.tick,"held":jump.down,"edge":edge,
                        "cooldown":self.v2_actions.dry.repeat.delay(),
                    })
                );
            }
            if landed {
                self.v2_actions.dry.powered = false;
                self.v2_actions.dry.velocity = 0.;
                self.speed_y = 0.;
            }
            if liquid {
                self.v2_actions.dry.powered = false;
                self.v2_actions.dry.repeat.release();
                self.v2_actions.dry.pressed = false;
                self.v2_actions.dry.clock.advance(remaining as f32);
                self.tick_ordinary(world, dir, false, (remaining as f32).min(0.1));
                break;
            }
            if self.feet.y < world.void_y() {
                *self = Self::spawn(world);
                break;
            }
        }
        self.v2_actions.dry.jumped = starts > 0;
        starts
    }

    /// Ordinary Creative: only two remapped Jump press edges may toggle
    /// flight. A held key is vertical movement, not a second press. The
    /// logical toggle clock is real frame time bounded at suspension (2s).
    pub(crate) fn tick_creative_actions(
        &mut self, world: &World, dir: Vec3, jump: ActionSample, sneak: bool, dt: f32,
    ) {
        self.tick_creative_inner(world,dir,jump,sneak,dt,None,None);
    }

    pub(crate) fn tick_creative_native_actions(
        &mut self, world: &World, dir: Vec3, jump: ActionSample, sneak: bool, dt: f32,
        batch:NativeButtonBatch,
    ) {
        self.tick_creative_inner(world,dir,jump,sneak,dt,Some(batch),None);
    }

    #[cfg(any(test, feature="candidate-flight-time264"))]
    pub(crate) fn tick_creative_timed_vertical(&mut self,world:&World,dir:Vec3,jump:ActionSample,sneak:bool,dt:f32,batch:NativeButtonBatch,frame:Option<VerticalFrame>) {
        // Newly armed/overflowed input has no coherent interval to bill.
        // Leave the native double-tap gesture intact but don't apply an
        // old held bit to an entire frame during focus/bind transitions.
        let neutral=VerticalFrame{elapsed_ms:0,spans:Vec::new()};
        self.tick_creative_inner(world,dir,jump,sneak,dt,Some(batch),Some(frame.as_ref().unwrap_or(&neutral)));
    }
    fn swept_flight_slice(&mut self,world:&World,horizontal:Vec3,axis:i8,seconds:f32)->bool {
        let request=(vec3(horizontal.x,axis as f32,horizontal.z)).normalize_or_zero()*6.*seconds;
        self.swept_flight_request(world,request)
    }
    fn swept_flight_request(&mut self,world:&World,request:Vec3)->bool {
        let moved=self.resolve(world,request,0.);
        Self::clamp_to_resident(world,&mut self.feet,0.301);
        self.feet.y=self.feet.y.clamp(-96.,159.-1.62);
        (request.y<0. && moved.y>request.y+1e-6) || crate::survival_app::dry_grounded_flying(self,world)
    }

    fn apply_flight_toggle(&mut self,world:&World){
        self.flying=!self.flying;
        self.speed_y=0.;
        self.v2_actions.dry.powered=false;
        self.v2_actions.dry.repeat.release();
        self.v2_actions.dry.velocity=0.;
        self.v2_actions.dry.pressed=false;
        if self.flying && crate::survival_app::dry_grounded_flying(self,world){
            // Donor ground activation jumps first; actual sweep preserves
            // the remaining low ceiling, not a teleport.
            self.resolve(world,Vec3::Y*dry_jump_scalar::jump_from_ground(0.) as f32,0.);
        }
    }

    fn tick_creative_inner(
        &mut self, world:&World, dir:Vec3, jump:ActionSample, sneak:bool, dt:f32,
        native_batch:Option<NativeButtonBatch>,vertical:Option<&VerticalFrame>,
    ) {
        debug_assert!(world.is_streaming());
        let Some(dt) = elapsed(dt) else {
            self.suspend_v2_input();
            return;
        };
        // Report the exact remapped action sample consumed by this frame.
        // A diagnostic down->up is stronger than guessing release merely
        // from a later presented frame under load. It cannot create edges.
        if std::env::var_os("ATOMIC_TEST_STREAM").is_some()
            && (jump.pressed || jump.down != self.v2_actions.flight.sampled_jump_down) {
            eprintln!("Atomic stream jump sample: {}",serde_json::json!({
                "tick":self.v2_actions.flight.clock.tick,
                "down":jump.down,"pressed":jump.pressed,
            }));
            self.v2_actions.flight.sampled_jump_down=jump.down;
        }
        let native=native_batch.is_some();
        let mut native_toggled=false;
        let began_in_flight=self.flying;
        if let Some(batch)=native_batch {
            // The physical sampled held bit still controls ascent. The
            // ordered native FIFO alone controls the double-tap gesture;
            // never also count the render-sampled boolean as a second edge.
            self.v2_actions.flight.tap.reset();
            self.v2_actions.flight.edges=0;
            let trace=std::env::var_os("ATOMIC_TEST_STREAM").is_some();
            if trace {
                if batch.reset {
                    eprintln!("Atomic stream native jump arm: {}",serde_json::json!({
                        "epoch_ms":batch.epoch_ms,"execution_tick":self.v2_actions.flight.clock.tick,
                    }));
                }
                for t in &batch.transitions {
                    eprintln!("Atomic stream native jump: {}",serde_json::json!({
                        "epoch_ms":batch.epoch_ms,"timestamp_ms":t.timestamp_ms,"down":t.down,
                        "repeat":t.repeat,"reset":batch.reset,
                        "execution_tick":self.v2_actions.flight.clock.tick,
                    }));
                }
            }
            let decisions=self.v2_actions.flight.native.consume(batch,jump.down);
            for decision in decisions{
                let before=self.flying;
                if decision.toggled {
                    self.apply_flight_toggle(world);native_toggled=true;
                }
                if trace {
                    eprintln!("Atomic stream flight: {}",serde_json::json!({
                        "tick":self.v2_actions.flight.clock.tick,"edge":true,"toggled":decision.toggled,
                        "flying_before":before,"flying_after":self.flying,"feet":self.feet.to_array(),
                        "ground_contact":false,"window":decision.window,
                        "native_timestamp_ms":decision.timestamp_ms,"event_tick":decision.event_tick,
                        "input_tick":decision.input_tick,"ordinal":decision.ordinal,
                    }));
                }
            }
        } else {
            self.v2_actions.flight.native.clear();
            if jump.pressed {
                self.v2_actions.flight.edges = self.v2_actions.flight.edges.saturating_add(1).min(2);
            }
        }
        let mut remaining = f64::from(dt);
        let mut first = true;
        while remaining > 0. {
            let (slice, tick) = self.v2_actions.flight.clock.slice(&mut remaining);
            let before = self.flying;
            // An edge first seen this frame belongs to the latest due logical
            // tick, not an earlier hitch tick. Queued short taps are retained.
            let edge = tick && remaining < TICK - 1e-8 && self.v2_actions.flight.edges > 0;
            if edge {
                self.v2_actions.flight.edges -= 1;
            }
            let toggled = !native && tick && self.v2_actions.flight.tap.tick(edge);
            if toggled {self.apply_flight_toggle(world);}
            let mut contact = false;
            if self.flying {
                // Do not change the pre-existing double-Jump gesture, the ordinary
                // grounded control path, or its launch/landing transition frame.
                // For an already airborne player use the physical durations.
                if let Some(v)=vertical.filter(|_|began_in_flight&&!native_toggled) {
                    if v.elapsed_ms==0 || v.spans.iter().all(|span|span.axis==0) {
                        // The OS milliseconds may not yet have advanced. With no
                        // physical time to charge there is no vertical movement.
                        contact=self.swept_flight_slice(world,dir,0,slice);
                    } else {
                        let scale=f64::from(v.elapsed_ms)/f64::from(dt);
                        let a=((f64::from(dt)-remaining-f64::from(slice))*scale).max(0.);
                        let b=((f64::from(dt)-remaining)*scale).min(f64::from(v.elapsed_ms));
                        for span in &v.spans {
                            let ms=b.min(f64::from(span.end_ms))-a.max(f64::from(span.begin_ms));
                            if ms>0. {
                                // Keep horizontal input on its original simulation time;
                                // only the two explicitly timed action axes use native ms.
                                let velocity=vec3(dir.x,span.axis as f32,dir.z).normalize_or_zero()*6.;
                                let sim=(ms/scale)as f32;let held=(ms*0.001)as f32;
                                if self.swept_flight_request(world,vec3(velocity.x*sim,velocity.y*held,velocity.z*sim)) {contact=true;break;}
                            }
                        }
                    }
                } else {
                    contact=self.swept_flight_slice(world,dir,(i32::from(jump.down)-i32::from(sneak))as i8,slice);
                }
                if contact {
                    self.flying = false;
                    self.speed_y = 0.;
                    self.v2_actions.flight.tap.reset();
                    self.v2_actions.flight.native.land(jump.down);
                }
            } else {
                // On a second press that turns flight off, do not turn that
                // same edge into a fresh ground jump. Landing is a real sweep.
                let grounded_jump = if toggled || (native_toggled && first) {
                    ActionSample::default()
                } else {
                    ActionSample {
                        pressed: first && jump.pressed,
                        down: jump.down,
                    }
                };
                self.tick_v2_dry(world, dir, grounded_jump, slice);
            }
            if (edge || toggled || contact) && std::env::var_os("ATOMIC_TEST_STREAM").is_some() {
                eprintln!(
                    "Atomic stream flight: {}",
                    serde_json::json!({
                        "tick":self.v2_actions.flight.clock.tick,"edge":edge,"toggled":toggled,
                        "flying_before":before,"flying_after":self.flying,"feet":self.feet.to_array(),
                        "ground_contact":contact,"window":self.v2_actions.flight.tap.window(),
                    })
                );
            }
            first = false;
        }
    }
    pub(crate) fn can_place_in_world(&self, world: &World, cell: Cell) -> bool {
        if !world.is_streaming() {
            return self.can_place(cell);
        }
        let block = Vec3::from_array(cell.map(|v| v as f32));
        !((self.feet + LOW).cmplt(block + Vec3::ONE - EPS).all()
            && (self.feet + HIGH).cmpgt(block + EPS).all())
    }
}
