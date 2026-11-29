//! Applies what a tick of the game scene asks for, clears the requests of a tick, and runs the
//! quit question of the game scene.

use std::collections::VecDeque;

use fenrir_utils::types::IRect;
use glam::IVec2;

use crate::core_entities::ENEMY_KIND_COUNT;
use crate::core_game_info::{GameInfo, MusicRequestKind, PauseKind, SoundOfGame};
use crate::core_input::InputCommand;
use crate::core_scenes::SceneKind;
use crate::scene_game::{SceneGameRequestKind, SceneGameResult, start_level_chosen_on_end_screen};
use crate::scenes::{return_to_menu_of_startup_scene, switch_world_to_scene_of_game_won};
use crate::view::determine_camera_based_on_player;
use crate::{
    QUIT_CHOICE_KIND_COUNT, QUIT_CHOICE_KINDS, QuitChoiceKind, SOUND_KIND_COUNT,
    calculate_index_of_quit_choice,
};

/// Applies the result of a tick of the game scene: plays its sounds, starts the next level or the
/// level of the start again, follows the player with the camera, stops the music, or switches to
/// the game won scene. The Odin pointers to the scene, the camera, the sounds, the music request
/// and the choices all point into the game, which this procedure reaches them through.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn apply_result_of_scene_game(
    game: &mut GameInfo<'_>,
    bombs_lit_at_a_time: i32,
    enemies_per_level: i32,
    enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
    enemy_max_speed_meters_per_second: i32,
    enemy_size: i32,
    level_at_the_start: i32,
    lives_at_the_start: i32,
    necromancer_spawn_ticks: i32,
    player_max_speed_meters_per_second: i32,
    player_size: i32,
    seed: u64,
    result: SceneGameResult,
    collider_player: IRect,
    level_size: IVec2,
    projection_size: IVec2,
    hud_height: f32,
) {
    for (sound, sound_of_the_result) in game.sounds.iter_mut().zip(result.sounds_to_play) {
        sound.to_play = sound.to_play || sound_of_the_result;
    }

    match result.request {
        SceneGameRequestKind::NextLevel => {
            let level = game.level + 1;
            start_level_chosen_on_end_screen(
                game,
                bombs_lit_at_a_time,
                enemies_per_level,
                enemy_hits_to_die,
                enemy_max_speed_meters_per_second,
                enemy_size,
                level_at_the_start,
                lives_at_the_start,
                necromancer_spawn_ticks,
                player_max_speed_meters_per_second,
                player_size,
                seed,
                level,
                true,
            );
            return;
        }
        SceneGameRequestKind::Restart => {
            start_level_chosen_on_end_screen(
                game,
                bombs_lit_at_a_time,
                enemies_per_level,
                enemy_hits_to_die,
                enemy_max_speed_meters_per_second,
                enemy_size,
                level_at_the_start,
                lives_at_the_start,
                necromancer_spawn_ticks,
                player_max_speed_meters_per_second,
                player_size,
                seed,
                level_at_the_start,
                false,
            );
            return;
        }
        SceneGameRequestKind::None | SceneGameRequestKind::GameWon => {}
    }

    game.camera = determine_camera_based_on_player(
        level_size,
        game.camera,
        collider_player,
        projection_size,
        hud_height,
    );
    if result.music_stops {
        game.music_request = MusicRequestKind::Stop;
    }

    if result.request == SceneGameRequestKind::GameWon {
        switch_world_to_scene_of_game_won(&mut game.current_scene);
    }
}

/// Clears what a tick asks of the game.
pub(crate) fn clear_requests_of_tick(
    quit_requested: &mut bool,
    music_request: &mut MusicRequestKind,
    sounds: &mut [SoundOfGame; SOUND_KIND_COUNT],
) {
    *quit_requested = false;
    *music_request = MusicRequestKind::None;
    for sound in sounds {
        sound.to_play = false;
    }
}

/// Closes the quit question.
pub(crate) const fn close_quit_question(pause: &mut PauseKind) {
    *pause = PauseKind::None;
}

/// Runs the quit question of the game scene with the commands of a tick: escape opens it with
/// continue marked, the keys and the pointer mark an answer, and choosing an answer closes it,
/// after yes in the startup scene.
///
/// Returns whether the world of the game runs in this tick.
#[must_use]
#[expect(
    clippy::collapsible_match,
    reason = "the commands are matched as the Odin procedure does"
)]
pub(crate) fn process_quit_question_of_scene_game(
    pause: &mut PauseKind,
    quit_choice: &mut QuitChoiceKind,
    scene_kind: &mut Option<SceneKind>,
    menu_chosen: &mut bool,
    music_request: &mut MusicRequestKind,
    commands: &VecDeque<InputCommand>,
) -> bool {
    let mut index = calculate_index_of_quit_choice(*quit_choice);
    let mut hovered = false;
    let mut selected_requested = false;
    let mut index_selected = index;
    if *pause == PauseKind::QuitQuestion {
        for command in commands {
            #[expect(
                clippy::wildcard_enum_match_arm,
                reason = "as the partial switch of the Odin code, the other commands do not answer the quit question"
            )]
            match command {
                InputCommand::SceneGameQuitYesChoicePointed => {
                    index = calculate_index_of_quit_choice(QuitChoiceKind::Yes);
                    hovered = true;
                }
                InputCommand::SceneGameQuitYesChoiceSelected => {
                    index_selected = calculate_index_of_quit_choice(QuitChoiceKind::Yes);
                    hovered = true;
                    selected_requested = true;
                }
                InputCommand::SceneGameQuitContinueChoicePointed => {
                    index = calculate_index_of_quit_choice(QuitChoiceKind::Continue);
                    hovered = true;
                }
                InputCommand::SceneGameQuitContinueChoiceSelected => {
                    index_selected = calculate_index_of_quit_choice(QuitChoiceKind::Continue);
                    hovered = true;
                    selected_requested = true;
                }
                _ => {}
            }
        }
    }

    let mut choose_requested = false;
    let mut quit_asked = false;
    for command in commands {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "as the partial switch of the Odin code, the other commands do not open or move the quit question"
        )]
        match command {
            InputCommand::QuitRequested => quit_asked = true,
            InputCommand::KeyChoose => choose_requested = true,
            InputCommand::KeySelectUp => {
                if *pause == PauseKind::QuitQuestion && !hovered && !choose_requested {
                    index = (index + QUIT_CHOICE_KIND_COUNT - 1) % QUIT_CHOICE_KIND_COUNT;
                }
            }
            InputCommand::KeySelectDown => {
                if *pause == PauseKind::QuitQuestion && !hovered && !choose_requested {
                    index = (index + 1) % QUIT_CHOICE_KIND_COUNT;
                }
            }
            _ => {}
        }
    }

    if selected_requested {
        index = index_selected;
    }

    if *pause == PauseKind::QuitQuestion {
        *quit_choice = QUIT_CHOICE_KINDS
            .get(index)
            .copied()
            .unwrap_or(QuitChoiceKind::Continue);
        if quit_asked {
            close_quit_question(pause);
        } else if choose_requested || selected_requested {
            match *quit_choice {
                QuitChoiceKind::Yes => {
                    close_quit_question(pause);
                    return_to_menu_of_startup_scene(scene_kind, menu_chosen, music_request);
                }
                QuitChoiceKind::Continue => close_quit_question(pause),
            }
        }
        return false;
    }

    if quit_asked {
        *pause = PauseKind::QuitQuestion;
        *quit_choice = QuitChoiceKind::Continue;

        return false;
    }

    true
}
