//! The table alone, in an app without a window, with the test in the place of
//! whoever runs the game.

use std::time::Duration;

use bevy::{
    camera::NormalizedRenderTarget,
    ecs::message::MessageCursor,
    picking::{
        backend::HitData,
        events::Pointer,
        pointer::{Location, PointerButton, PointerId},
    },
    prelude::*,
    scene::ScenePlugin,
    state::app::StatesPlugin,
    time::TimeUpdateStrategy,
    window::{RequestRedraw, WindowRef},
};
use proptest::prelude::*;
use shuftlib::{
    cards::italian::{ItalianRank, Suit},
    tressette::{PerSeat, Seat, TressetteCard},
};

use super::{Card, GameOver, TablePlugin};
use crate::{
    assets::CardImages,
    game::{
        felt::{Badge, Glow},
        layout::{Place, TableLayout},
        messages::{PlayCard, TableEvent, TableNow, TableUpdate},
    },
    state::{AppState, StatePlugin},
};

/// How far each frame moves the clock.
const FRAME: Duration = Duration::from_millis(100);
/// Frames enough for anything the table does to be over.
const SETTLE_FRAMES: usize = 100;
const SCREEN: Vec2 = Vec2::new(1280., 720.);
/// A phone held upright, unlike the screen the table starts on.
pub(super) const UPRIGHT: Vec2 = Vec2::new(411., 923.);

#[derive(Resource, Default)]
struct GamesOver(usize);

pub(super) struct Table {
    pub app: App,
    plays: MessageCursor<PlayCard>,
    window: Entity,
}

impl Table {
    /// A table with a game just entered, and nothing on it yet.
    pub fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            AssetPlugin::default(),
            ScenePlugin,
            StatePlugin,
            TablePlugin,
        ))
        .init_asset::<Image>()
        .add_message::<RequestRedraw>()
        .insert_resource(TableLayout::new(SCREEN, 0.))
        .insert_resource(CardImages::blank())
        .insert_resource(Glow(Handle::default()))
        .insert_resource(Badge(Handle::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .init_resource::<GamesOver>()
        .add_observer(|_: On<GameOver>, mut over: ResMut<GamesOver>| over.0 += 1);
        app.finish();
        app.cleanup();
        let window = app.world_mut().spawn(Window::default()).id();
        let mut table = Self {
            app,
            plays: MessageCursor::default(),
            window,
        };
        table.go_to(AppState::InGame);
        table
    }

    pub fn go_to(&mut self, state: AppState) {
        self.app
            .world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(state);
        self.app.update();
    }

    pub fn tell(&mut self, updates: impl IntoIterator<Item = TableUpdate>) {
        for update in updates {
            self.app.world_mut().write_message(update);
        }
        self.app.update();
    }

    /// Lets `frames` go by.
    pub fn pass(&mut self, frames: usize) {
        for _ in 0..frames {
            self.app.update();
        }
    }

    /// Lets frames go by until `done`, which anything the table does is long
    /// enough for.
    pub fn pass_until(&mut self, mut done: impl FnMut(&mut Self) -> bool) {
        for _ in 0..SETTLE_FRAMES {
            if done(self) {
                return;
            }
            self.pass(1);
        }
        panic!("the table never got there");
    }

    pub fn card_size(&mut self, card: TressetteCard) -> Option<Vec2> {
        let entity = self.entity(card)?;
        self.app.world().get::<Sprite>(entity)?.custom_size
    }

    /// How big the layout has a card at `place`.
    pub fn size(&self, place: Place) -> Vec2 {
        self.app.world().resource::<TableLayout>().card_size(place)
    }

    pub fn settle(&mut self) {
        self.pass(SETTLE_FRAMES);
    }

    pub fn resize(&mut self, size: Vec2) {
        self.app
            .world_mut()
            .insert_resource(TableLayout::new(size, 0.));
        self.app.update();
    }

    pub fn tap(&mut self, card: TressetteCard) {
        let entity = self.entity(card).expect("the card is on the table");
        let target = WindowRef::Entity(self.window)
            .normalize(Some(self.window))
            .expect("a window reference");
        let location = Location {
            target: NormalizedRenderTarget::Window(target),
            position: Vec2::ZERO,
        };
        self.app.world_mut().trigger(PointerClick {
            entity,
            pointer: Pointer::new(PointerId::Mouse, location),
            button: PointerButton::Primary,
            hit: HitData::new(self.window, 0., None, None),
            duration: FRAME,
            count: 1,
        });
        self.app.update();
    }

    /// The cards picked since the last call.
    pub fn picked(&mut self) -> Vec<TressetteCard> {
        let messages = self.app.world().resource::<Messages<PlayCard>>();
        self.plays.read(messages).map(|play| play.0).collect()
    }

    pub fn entity(&mut self, card: TressetteCard) -> Option<Entity> {
        let mut cards = self.app.world_mut().query::<(Entity, &Card)>();
        cards
            .iter(self.app.world())
            .find(|(_, held)| held.0 == card)
            .map(|(entity, _)| entity)
    }

    pub fn cards_on_table(&mut self) -> usize {
        let mut cards = self.app.world_mut().query::<&Card>();
        cards.iter(self.app.world()).count()
    }

    /// Where the centre of `card` is on screen, if it's on the table.
    pub fn position(&mut self, card: TressetteCard) -> Option<Vec2> {
        let entity = self.entity(card)?;
        let transform = self.app.world().get::<Transform>(entity)?;
        Some(transform.translation.truncate())
    }

    /// Where the layout has `place`.
    pub fn place(&self, place: Place) -> Vec2 {
        self.app.world().resource::<TableLayout>().position(place)
    }

    pub fn games_over(&self) -> usize {
        self.app.world().resource::<GamesOver>().0
    }
}

pub(super) fn deck() -> Vec<TressetteCard> {
    Suit::ALL
        .into_iter()
        .flat_map(|suit| {
            ItalianRank::ALL
                .into_iter()
                .map(move |rank| TressetteCard::new(rank, suit))
        })
        .collect()
}

/// Distinct cards, in any order.
pub(super) fn cards(
    count: impl Into<prop::sample::SizeRange>,
) -> impl Strategy<Value = Vec<TressetteCard>> {
    prop::sample::subsequence(deck(), count).prop_shuffle()
}

pub(super) fn other_seat() -> impl Strategy<Value = Seat> {
    prop::sample::select(vec![Seat::East, Seat::North, Seat::West])
}

pub(super) fn update(events: Vec<TableEvent>) -> TableUpdate {
    TableUpdate {
        events,
        now: TableNow::default(),
    }
}

/// The player is dealt `hand`, and may play `playable` of it.
pub(super) fn deal(hand: &[TressetteCard], playable: &[TressetteCard]) -> TableUpdate {
    TableUpdate {
        events: vec![TableEvent::Dealt {
            hand: hand.to_vec(),
        }],
        now: TableNow {
            to_act: (!playable.is_empty()).then_some(Seat::South),
            playable: playable.to_vec(),
            hand_sizes: PerSeat::from_fn(|_| hand.len()),
        },
    }
}

pub(super) fn played(seat: Seat, card: TressetteCard) -> TableUpdate {
    update(vec![TableEvent::Played { seat, card }])
}
