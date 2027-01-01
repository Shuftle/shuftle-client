//! Pieces the screens are built from.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::{Checked, Pressed},
    ui_widgets::{
        Activate, Button, ControlOrientation, RadioButton, RadioGroup, ScrollArea, Scrollbar,
        ScrollbarDragState, ScrollbarThumb,
    },
};

use super::{
    text::{body, button_label, heading, icon_label, section},
    theme::*,
};
use crate::{
    game::layout::{BAR_HEIGHT, SAFE_TOP},
    state::Screen,
};

/// How a button or option looks, shaded by what Bevy's widgets track:
/// pressed, hovered and chosen.
#[derive(Component, Default, Clone, Copy)]
pub enum ButtonLook {
    /// Solid muted green, for most buttons and for options.
    #[default]
    Muted,
    /// Solid gold, for the main action of a screen.
    Gold,
    /// Only its text, for the way back and for links.
    Bare,
}

/// An underlined line of text that can be tapped, for an action on the side.
pub fn link_button(label: &str) -> impl Scene {
    let ignore = Pickable::IGNORE;
    bsn! {
        @button(ButtonLook::Bare, BUTTON_PADDING, BUTTON_RADIUS)
        Node { min_height: px(MIN_TAP) }
        Children [
            @body(label)
            TextColor(TEXT_DIM)
            Underline
            // Taps land on the button, not its label.
            ignore
        ]
    }
}

/// A button, as wide as its column allows, for any action but the main one.
pub fn menu_button(label: &str) -> impl Scene {
    wide_button(label, ButtonLook::Muted)
}

/// The gold button of a screen's main action, sized like [`menu_button`].
pub fn main_button(label: &str) -> impl Scene {
    wide_button(label, ButtonLook::Gold)
}

fn wide_button(label: &str, look: ButtonLook) -> impl Scene {
    bsn! {
        @button(look, BUTTON_PADDING, BUTTON_RADIUS)
        Node {
            width: FULL,
            max_width: px(BUTTON_MAX_WIDTH),
            min_height: px(BUTTON_HEIGHT),
        }
        Children [ @button_label(label, label_color(look)) ]
    }
}

/// A tall button with `content` in a column, spread over its height, as wide
/// as its column.
pub fn tile_button(content: impl SceneList) -> impl Scene {
    bsn! {
        @button(ButtonLook::Muted, TILE_PADDING, TILE_RADIUS)
        Node {
            height: px(TILE_HEIGHT),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
        }
        Children [ {content} ]
    }
}

fn button(look: ButtonLook, padding: Vec2, radius: f32) -> impl Scene {
    let (background, edge) = shade(look, false, false, false);
    let shadow = match look {
        ButtonLook::Bare => BoxShadow::default(),
        ButtonLook::Muted | ButtonLook::Gold => soft_shadow(),
    };
    bsn! {
        look
        shadow
        Button
        Hovered
        Node {
            padding: {UiRect::axes(px(padding.x), px(padding.y))},
            border: {UiRect::all(px(BORDER))},
            border_radius: {BorderRadius::all(px(radius))},
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        BackgroundColor(background)
        BorderColor::all(edge)
    }
}

/// The shadow that lifts a button, option or card off the felt.
pub fn soft_shadow() -> BoxShadow {
    BoxShadow::new(SHADOW, px(0), px(SHADOW_OFFSET), px(0), px(SHADOW_BLUR))
}

/// The colour of the label on a button with `look`.
fn label_color(look: ButtonLook) -> Color {
    match look {
        ButtonLook::Muted | ButtonLook::Bare => TEXT,
        ButtonLook::Gold => INK,
    }
}

/// The value an option in a row of choices stands for.
#[derive(Component, Clone, Default)]
pub struct Choice<T: Clone + Default + Send + Sync + Unpin + 'static>(pub T);

/// An option in a row of choices: the value it stands for, its name, and the
/// image above it, by its path in the assets, shown at the size of a card.
pub struct ChoiceOption<T> {
    pub value: T,
    pub name: &'static str,
    pub image: String,
}

/// A row of choices: `label` above a tile per option, all sharing the row's
/// width equally, with the one whose value is `chosen` checked. Picking one triggers
/// `ValueChange<Entity>` on the row, with the tile's entity, whose [`Choice`]
/// holds the value.
pub fn choice_row<T: Clone + Default + PartialEq + Send + Sync + Unpin + 'static>(
    label: &str,
    options: Vec<ChoiceOption<T>>,
    chosen: &T,
) -> impl Scene {
    let options: Vec<_> = options
        .into_iter()
        .map(|ChoiceOption { value, name, image }| {
            let checked = (value == *chosen).then_some(bsn! { Checked });
            bsn! { @choice(name, image) Choice::<T>(value) @{checked} }
        })
        .collect();
    bsn! {
        Node {
            width: FULL,
            flex_direction: FlexDirection::Column,
            row_gap: px(ITEM_GAP),
        }
        Children [
            @section(label)
            --
            Node {
                width: FULL,
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(CHOICE_GAP),
                row_gap: px(CHOICE_GAP),
            }
            RadioGroup
            Children [ {options} ]
        ]
    }
}

/// An option in a row of choices: a tile with its image above `name`, shaded
/// like a button, with a gold edge while it's the chosen one.
fn choice(name: &str, image: String) -> impl Scene {
    let ignore = Pickable::IGNORE;
    let (background, edge) = shade(ButtonLook::Muted, false, false, false);
    let shadow = soft_shadow();
    bsn! {
        ButtonLook::Muted
        shadow
        RadioButton
        Hovered
        Node {
            flex_grow: 1.,
            flex_basis: px(CHOICE_MIN_WIDTH),
            min_width: px(0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(CHOICE_GAP),
            padding: {UiRect::axes(px(CHOICE_PADDING.x), px(CHOICE_PADDING.y))},
            border: {UiRect::all(px(CHOICE_BORDER))},
            border_radius: {BorderRadius::all(px(BUTTON_RADIUS))},
        }
        BackgroundColor(background)
        BorderColor::all(edge)
        Children [
            Node {
                width: px(PREVIEW_WIDTH),
                height: px(PREVIEW_HEIGHT),
                border_radius: {BorderRadius::all(px(PREVIEW_RADIUS))},
            }
            ImageNode { image: {image} }
            ignore
            --
            @body(name)
            TextFont { font_size: FontSize::Px(FONT_CHOICE) }
            // A name too long for the option goes on more lines, even inside
            // a word.
            TextLayout {
                justify: Justify::Center,
                linebreak: LineBreak::WordOrCharacter,
            }
            // Taps land on the option, not its name.
            ignore
        ]
    }
}

/// Padding that keeps a full screen's content off its edges, and below the
/// room phones keep for the status bar and camera.
pub fn screen_padding() -> UiRect {
    UiRect {
        top: px(SAFE_TOP + GUTTER),
        ..UiRect::all(px(GUTTER))
    }
}

/// The dimmed screen behind a dialog, over the rest, with the dialog in its
/// middle.
pub fn backdrop() -> impl Scene {
    bsn! {
        @full_screen()
        Node {
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            padding: {UiRect::all(px(DIALOG_MARGIN))},
        }
        BackgroundColor(SCRIM)
        GlobalZIndex(1)
    }
}

/// The box of a dialog on a [`backdrop`], with its content in a centred column.
pub fn dialog_box() -> impl Scene {
    bsn! {
        Node {
            width: FULL,
            max_width: px(DIALOG_MAX_WIDTH),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(ITEM_GAP),
            padding: {UiRect::axes(px(DIALOG_PADDING.x), px(DIALOG_PADDING.y))},
            border: {UiRect::all(px(DIALOG_EDGE))},
            border_radius: {BorderRadius::all(px(DIALOG_RADIUS))},
        }
        BackgroundColor(SURFACE)
        BorderColor::all(GOLD)
    }
}

/// A node covering the whole screen, over whatever else is on it.
pub fn full_screen() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: FULL,
            height: FULL,
        }
    }
}

/// A node taking as much of its parent's room, along the parent's direction,
/// as each sibling that is one too, whatever its content.
pub fn equal_share() -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.,
            flex_basis: px(0),
        }
    }
}

/// A full screen shown while in `screen`: a bar at the top with a back arrow
/// and `title`, which stays put, and `body` below, in a centred column, which
/// scrolls when it doesn't fit.
pub fn screen(screen: Screen, title: &str, body: impl SceneList) -> impl Scene {
    let scoped = DespawnOnExit(screen);
    bsn! {
        @full_screen()
        Node {
            flex_direction: FlexDirection::Column,
        }
        scoped
        Children [
            @app_bar(bsn_list! {
                @back_arrow()
                on(back)
                --
                @heading(title)
            })
            --
            // The rest of the screen, scrolling, with a scrollbar on the right.
            Node {
                width: FULL,
                flex_grow: 1.,
                min_height: px(0),
            }
            Children [
                #Body
                Node {
                    flex_grow: 1.,
                    min_width: px(0),
                    overflow: Overflow::scroll_y(),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: {UiRect::all(px(GUTTER))},
                }
                ScrollArea
                DragScroll
                Children [
                    Node {
                        width: FULL,
                        max_width: px(CONTENT_MAX_WIDTH),
                        flex_grow: 1.,
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(ITEM_GAP),
                    }
                    Children [ {body} ]
                ]
                --
                Node {
                    width: px(SCROLLBAR_WIDTH),
                    margin: {UiRect::axes(px(SCROLLBAR_MARGIN), px(GUTTER))},
                }
                Scrollbar {
                    target: #Body,
                    orientation: ControlOrientation::Vertical,
                    min_thumb_length: SCROLLBAR_MIN_THUMB,
                }
                Children [
                    Hovered
                    ScrollbarThumb {
                        border_radius: {BorderRadius::all(px(SCROLLBAR_WIDTH * 0.5))},
                    }
                    BackgroundColor(THUMB)
                ]
            ]
        ]
    }
}

/// The thumbs whose look may have changed: hovered, dragged, or resized as
/// their content changed.
pub type ThumbChanged = (
    With<ScrollbarThumb>,
    Or<(
        Changed<Hovered>,
        Changed<ScrollbarDragState>,
        Changed<ComputedNode>,
    )>,
);

/// Shades the scrollbar thumbs whose state changed: lighter while hovered or
/// dragged, and hidden while the content fits, when the thumb fills its whole
/// track.
pub fn shade_thumbs(
    mut thumbs: Query<
        (
            &Hovered,
            &ScrollbarDragState,
            &ComputedNode,
            &ChildOf,
            &mut BackgroundColor,
        ),
        ThumbChanged,
    >,
    tracks: Query<&ComputedNode, With<Scrollbar>>,
) {
    for (hovered, drag, thumb, track, mut background) in &mut thumbs {
        let fills_track = tracks
            .get(track.parent())
            .is_ok_and(|track| thumb.size().y >= track.size().y);
        let color = if fills_track {
            Color::NONE
        } else if hovered.get() || drag.dragging {
            THUMB_ACTIVE
        } else {
            THUMB
        };
        background.set_if_neq(BackgroundColor(color));
    }
}

/// The bar at the top of every screen and of the table, below the room phones
/// keep for the status bar and camera, with `content` in a row.
pub fn app_bar(content: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            width: FULL,
            height: {px(SAFE_TOP + BAR_HEIGHT)},
            align_items: AlignItems::Center,
            column_gap: px(ITEM_GAP),
            padding: {UiRect {
                top: px(SAFE_TOP),
                left: px(GUTTER),
                right: px(GUTTER),
                ..default()
            }},
        }
        Children [ {content} ]
    }
}

/// The arrow back to the screen above, as big as Android's minimum touch
/// target.
pub fn back_arrow() -> impl Scene {
    bsn! {
        @button(ButtonLook::Bare, Vec2::ZERO, MIN_TAP * 0.5)
        Node {
            width: px(MIN_TAP),
            height: px(MIN_TAP),
            flex_shrink: 0.,
        }
        Children [ @icon_label("←") ]
    }
}

/// A node that scrolls when it's dragged.
#[derive(Component, Default, Clone)]
pub struct DragScroll {
    /// Where it was scrolled to when the drag started.
    start: Vec2,
}

/// Remembers where a dragged node was scrolled to.
pub fn drag_scroll_start(
    drag: On<PointerDragStart>,
    mut nodes: Query<(&ComputedNode, &mut DragScroll)>,
) {
    if let Ok((node, mut scroll)) = nodes.get_mut(drag.entity) {
        scroll.start = node.scroll_position * node.inverse_scale_factor;
    }
}

/// Scrolls a dragged node by as much as the pointer moved, the other way.
pub fn drag_scroll(
    drag: On<PointerDrag>,
    ui_scale: Res<UiScale>,
    mut nodes: Query<(&DragScroll, &mut ScrollPosition)>,
) {
    if let Ok((scroll, mut position)) = nodes.get_mut(drag.entity) {
        position.0 = (scroll.start - drag.distance / ui_scale.0).max(Vec2::ZERO);
    }
}

/// Goes to the screen above this one.
fn back(_: On<Activate>, screen: Res<State<Screen>>, mut next: ResMut<NextState<Screen>>) {
    if let Some(parent) = screen.get().parent() {
        next.set(parent);
    }
}

/// The buttons and options whose look may have changed: pressed, hovered or
/// chosen, as Bevy's widgets track it.
pub type ShadeChanged = (
    With<ButtonLook>,
    Or<(Changed<Pressed>, Changed<Hovered>, Added<Checked>)>,
);

/// Shades the buttons and options whose state changed, or that lost `Pressed`
/// or `Checked`.
pub fn shade_buttons(
    mut buttons: Query<(
        &ButtonLook,
        Has<Pressed>,
        &Hovered,
        Has<Checked>,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    changed: Query<Entity, ShadeChanged>,
    mut unpressed: RemovedComponents<Pressed>,
    mut unchecked: RemovedComponents<Checked>,
) {
    let entities: Vec<Entity> = changed
        .iter()
        .chain(unpressed.read())
        .chain(unchecked.read())
        .collect();
    for entity in entities {
        if let Ok((look, pressed, hovered, checked, mut background, mut border)) =
            buttons.get_mut(entity)
        {
            let (color, edge) = shade(*look, pressed, hovered.get(), checked);
            background.set_if_neq(BackgroundColor(color));
            border.set_if_neq(BorderColor::all(edge));
        }
    }
}

/// Returns the background and edge of a button or option with `look`: darker
/// while the pointer is over it or presses it, and with a gold edge while it's
/// the chosen option.
fn shade(look: ButtonLook, pressed: bool, hovered: bool, checked: bool) -> (Color, Color) {
    let [idle, over, down] = match look {
        ButtonLook::Muted => [BUTTON, BUTTON_HOVERED, BUTTON_PRESSED],
        ButtonLook::Gold => [GOLD, GOLD_HOVERED, GOLD_PRESSED],
        ButtonLook::Bare => [Color::NONE, BARE_HOVERED, BARE_PRESSED],
    };
    let background = match (pressed, hovered) {
        (true, _) => down,
        (false, true) => over,
        (false, false) => idle,
    };
    (background, if checked { GOLD } else { Color::NONE })
}
