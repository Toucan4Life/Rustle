use crate::WordleSolver::{self, WordleEntity};
use dioxus::events::{FormEvent, FormValue};
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use gloo_timers::future::TimeoutFuture;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::{spawn_local, JsFuture};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_rayon::init_thread_pool;

pub fn launch() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        dioxus::launch(App);
    }

    #[cfg(target_arch = "wasm32")]
    {
        spawn_local(async {
            let thread_count = web_sys::window()
                .map(|window| window.navigator().hardware_concurrency())
                .filter(|count| count.is_finite() && *count >= 1.0)
                .map(|count| count.floor() as usize)
                .unwrap_or(1);

            if JsFuture::from(init_thread_pool(thread_count)).await.is_ok() {
                WordleSolver::set_wasm_threads_enabled(true);
            }

            dioxus::launch(App);
        });
    }
}

#[derive(Clone, PartialEq, Default)]
struct SolverState {
    steps: Vec<(String, String)>,
    word_length: usize,
    first_char: String,
}

#[derive(Clone, PartialEq, Default)]
struct RecommendationData {
    recommended: Vec<WordleEntity>,
    possible: Vec<WordleEntity>,
}

fn form_text_value(event: &FormEvent, name: &str) -> String {
    match event.data.get_first(name) {
        Some(FormValue::Text(value)) => value,
        Some(FormValue::File(_)) | None => String::new(),
    }
}

fn sanitize_letters(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .chars()
        .filter(|character| character.is_alphabetic())
        .collect()
}

fn sanitize_pattern(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}

fn setup_summary(value: &SolverState) -> String {
    if value.word_length == 0 {
        "Not set".to_string()
    } else {
        format!("{} letters", value.word_length)
    }
}

fn first_char_summary(value: &SolverState) -> String {
    if value.first_char.is_empty() {
        "Any".to_string()
    } else {
        value.first_char.to_uppercase()
    }
}

fn solver_status(value: &SolverState) -> String {
    if value.word_length == 0 {
        "Waiting".to_string()
    } else if value.steps.is_empty() {
        "Ready".to_string()
    } else {
        format!("{} guesses", value.steps.len())
    }
}

fn total_entropy_label(count: usize) -> String {
    if count == 0 {
        "0.00 bits".to_string()
    } else {
        format!("{:.2} bits", WordleSolver::get_uniform_entropy(count as i32))
    }
}

fn format_frequency(value: f32) -> String {
    format!("{value:.2}")
}

fn format_entropy(value: f32) -> String {
    format!("{value:.2} bits")
}

const UNSET_PATTERN_VALUE: char = '-';

fn empty_pattern_tiles(length: usize) -> Vec<char> {
    vec![UNSET_PATTERN_VALUE; length]
}

fn is_pattern_value_selected(value: char) -> bool {
    matches!(value, '0' | '1' | '2')
}

fn next_pattern_value(value: char) -> char {
    match value {
        '0' => '1',
        '1' => '2',
        '2' => UNSET_PATTERN_VALUE,
        _ => '0',
    }
}

fn pattern_picker_button_class(value: char) -> &'static str {
    match value {
        '0' => "pattern-button status-miss",
        '1' => "pattern-button status-close",
        '2' => "pattern-button status-hit",
        _ => "pattern-button pattern-button-empty",
    }
}

fn pattern_picker_label(value: char) -> &'static str {
    match value {
        '0' => "Miss",
        '1' => "Present",
        '2' => "Match",
        _ => "Unset",
    }
}

fn selected_pattern_value(values: &[char]) -> String {
    values
        .iter()
        .filter(|&&value| is_pattern_value_selected(value))
        .collect()
}

fn pattern_tiles_complete(values: &[char], expected_length: usize) -> bool {
    values.len() == expected_length
        && values
            .iter()
            .all(|&value| is_pattern_value_selected(value))
}

fn pattern_picker_summary(values: &[char]) -> String {
    if values.is_empty() {
        return "Click each tile to match Wordle's gray, yellow, or green feedback.".to_string();
    }

    let remaining = values
        .iter()
        .filter(|&&value| !is_pattern_value_selected(value))
        .count();

    if remaining > 0 {
        let suffix = if remaining == 1 { "" } else { "s" };
        format!("Choose feedback for {remaining} more letter{suffix}.")
    } else {
        let summary = values
            .iter()
            .map(|&value| tile_title(value).to_lowercase())
            .collect::<Vec<_>>()
            .join(", ");
        format!("Selected: {summary}.")
    }
}

fn pattern_tile_class(value: char) -> &'static str {
    match value {
        '0' => "tile tile-miss",
        '1' => "tile tile-close",
        '2' => "tile tile-hit",
        _ => "tile tile-empty",
    }
}

fn tile_title(value: char) -> &'static str {
    match value {
        '0' => "Miss",
        '1' => "Misplaced",
        '2' => "Correct",
        _ => "Unset",
    }
}

fn build_setup_state(raw_word_length: &str, raw_first_char: &str) -> Result<SolverState, String> {
    let first_char = sanitize_letters(raw_first_char)
        .chars()
        .next()
        .map(|character| character.to_string())
        .unwrap_or_default();

    match raw_word_length.trim().parse::<usize>() {
        Ok(word_length) if (3..=12).contains(&word_length) => Ok(SolverState {
            first_char,
            word_length,
            steps: Vec::new(),
        }),
        Ok(_) => Err("Choose a word length between 3 and 12.".to_string()),
        Err(_) => Err("Enter a valid whole number for the word length.".to_string()),
    }
}

fn validate_guess_input(
    raw_word: &str,
    raw_pattern: &str,
    expected_length: usize,
) -> Result<(String, String), String> {
    let word = sanitize_letters(raw_word);
    let pattern = sanitize_pattern(raw_pattern);

    if word.chars().count() != expected_length {
        Err(format!("The guess must be exactly {expected_length} letters."))
    } else if pattern.chars().count() != expected_length {
        Err(format!("Select feedback for each of the {expected_length} letters."))
    } else if !pattern.chars().all(|character| matches!(character, '0' | '1' | '2')) {
        Err("Feedback can only be miss, misplaced, or correct.".to_string())
    } else {
        Ok((word, pattern))
    }
}

fn compute_recommendations(state: &SolverState) -> RecommendationData {
    if state.word_length == 0 {
        return RecommendationData::default();
    }

    let mut recommended = WordleSolver::retrieve_recommended_words(
        &state.steps,
        state.word_length,
        &state.first_char,
    );
    recommended.sort_by(|a, b| b.entropy.partial_cmp(&a.entropy).unwrap());

    let mut possible = recommended
        .iter()
        .filter(|entity| entity.is_candidate)
        .cloned()
        .collect::<Vec<_>>();
    possible.sort_by(|a, b| b.frequency.partial_cmp(&a.frequency).unwrap());

    RecommendationData {
        recommended,
        possible,
    }
}

fn queue_recommendation_refresh(
    next_state: SolverState,
    mut solver_state: Signal<SolverState>,
    mut recommendation_data: Signal<RecommendationData>,
    mut is_loading: Signal<bool>,
    mut request_version: Signal<u64>,
) {
    let next_request_version = (*request_version.read()).wrapping_add(1);
    request_version.set(next_request_version);
    solver_state.set(next_state.clone());
    recommendation_data.set(RecommendationData::default());
    is_loading.set(true);

    spawn(async move {
        #[cfg(target_arch = "wasm32")]
        TimeoutFuture::new(0).await;

        let next_recommendations = compute_recommendations(&next_state);

        if *request_version.read() == next_request_version {
            recommendation_data.set(next_recommendations);
            is_loading.set(false);
        }
    });
}

fn reset_solver(
    mut solver_state: Signal<SolverState>,
    mut recommendation_data: Signal<RecommendationData>,
    mut is_loading: Signal<bool>,
    mut request_version: Signal<u64>,
) {
    let next_request_version = (*request_version.read()).wrapping_add(1);
    request_version.set(next_request_version);
    is_loading.set(false);
    solver_state.set(SolverState::default());
    recommendation_data.set(RecommendationData::default());
}

#[component]
fn App() -> Element {
    let solver_state = use_signal(SolverState::default);
    let recommendation_data = use_signal(RecommendationData::default);
    let is_loading = use_signal(|| false);
    let request_version = use_signal(|| 0_u64);

    let state = solver_state.read().clone();
    let recommendations = recommendation_data.read().clone();
    let loading = *is_loading.read();

    rsx! {
        link { rel: "stylesheet", href: "/app.css" }
        main { class: "app-shell",
            section { class: "hero",
                div { class: "hero-copy",
                    p { class: "eyebrow", "Wordle solver" }
                    h1 { "Rustle" }
                    p {
                        "A quiet interface for setting the puzzle once, recording each guess, and reading the strongest next moves."
                    }
                }
                div { class: "metric-grid",
                    SummaryStat { label: "Puzzle", value: setup_summary(&state) }
                    SummaryStat {
                        label: "Starts with",
                        value: first_char_summary(&state),
                    }
                    SummaryStat { label: "Status", value: solver_status(&state) }
                }
            }

            if let Some(message) = WordleSolver::thread_status_message() {
                p { class: "notice notice-info", "{message}" }
            }

            div { class: "content-grid",
                aside { class: "panel panel-sticky",
                    WordleInput {
                        state: state.clone(),
                        is_loading: loading,
                        solver_state,
                        recommendation_data,
                        loading_signal: is_loading,
                        request_version,
                    }
                }
                section { class: "results-stack",
                    Recommendations {
                        state,
                        recommendation_data: recommendations,
                        is_loading: loading,
                    }
                }
            }
        }
    }
}

#[component]
fn SummaryStat(label: &'static str, value: String) -> Element {
    rsx! {
        div { class: "metric-card",
            span { class: "metric-value", "{value}" }
            p { class: "metric-label", "{label}" }
        }
    }
}

#[component]
fn SectionIntro(title: &'static str, copy: &'static str) -> Element {
    rsx! {
        div { class: "section-head",
            h2 { class: "section-title", "{title}" }
            p { class: "section-copy", "{copy}" }
        }
    }
}

#[component]
fn EmptyState(title: &'static str, copy: &'static str) -> Element {
    rsx! {
        div { class: "empty-state",
            div { class: "empty-inner",
                h2 { class: "empty-title", "{title}" }
                p { class: "empty-copy", "{copy}" }
            }
        }
    }
}

#[component]
fn BusyLabel(is_loading: bool, idle: &'static str, busy: &'static str) -> Element {
    rsx! {
        span { class: "button-content",
            if is_loading {
                span { class: "spinner spinner-light", aria_hidden: "true" }
            }
            if is_loading {
                "{busy}"
            } else {
                "{idle}"
            }
        }
    }
}

#[component]
fn PatternPicker(
    word_length: usize,
    is_loading: bool,
    pattern_tiles: Signal<Vec<char>>,
    notice: Signal<String>,
) -> Element {
    let saved_tiles = pattern_tiles.read().clone();
    let tiles = if saved_tiles.len() == word_length {
        saved_tiles
    } else {
        empty_pattern_tiles(word_length)
    };
    let selected_pattern = selected_pattern_value(&tiles);
    let has_feedback = tiles
        .iter()
        .any(|&value| is_pattern_value_selected(value));

    rsx! {
        div { class: "field pattern-field",
            div { class: "feedback-head",
                span { class: "field-label", "Response" }
                if has_feedback {
                    button {
                        class: "button button-ghost button-small",
                        r#type: "button",
                        disabled: is_loading,
                        onclick: move |_| {
                            pattern_tiles.set(empty_pattern_tiles(word_length));
                            notice.set(String::new());
                        },
                        "Clear feedback"
                    }
                }
            }
            input { r#type: "hidden", name: "pattern", value: selected_pattern }
            div { class: "feedback-grid",
                {
                    tiles
                        .iter()
                        .enumerate()
                        .map(|(index, value)| {
                            let current_value = *value;
                            let title = tile_title(current_value);
                            let badge = pattern_picker_label(current_value);
                            rsx! {
                                button {
                                    key: "feedback-{index}-{current_value}",
                                    class: pattern_picker_button_class(current_value),
                                    r#type: "button",
                                    title: "{title}",
                                    aria_label: "Letter {index + 1}: {title}. Activate to cycle feedback.",
                                    disabled: is_loading,
                                    onclick: move |_| {
                                        let mut next_tiles = {
                                            let current_tiles = pattern_tiles.read().clone();
                                            if current_tiles.len() == word_length {
                                                current_tiles
                                            } else {
                                                empty_pattern_tiles(word_length)
                                            }
                                        };

                                        if let Some(tile) = next_tiles.get_mut(index) {
                                            *tile = next_pattern_value(*tile);
                                        }

                                        pattern_tiles.set(next_tiles);
                                        notice.set(String::new());
                                    },
                                    span { class: "pattern-button-index", "{index + 1}" }
                                    span { class: "pattern-button-label", "{badge}" }
                                }
                            }
                        })
                }
            }
            p { class: "field-help", "{pattern_picker_summary(&tiles)}" }
        }
    }
}

#[component]
fn WordleInput(
    state: SolverState,
    is_loading: bool,
    solver_state: Signal<SolverState>,
    recommendation_data: Signal<RecommendationData>,
    loading_signal: Signal<bool>,
    request_version: Signal<u64>,
) -> Element {
    let mut setup_notice = use_signal(String::new);
    let mut guess_notice = use_signal(String::new);
    let mut guess_pattern_tiles = use_signal(|| empty_pattern_tiles(state.word_length));
    let visible_pattern_tiles = {
        let saved_tiles = guess_pattern_tiles.read().clone();
        if saved_tiles.len() == state.word_length {
            saved_tiles
        } else {
            empty_pattern_tiles(state.word_length)
        }
    };
    let is_pattern_ready = pattern_tiles_complete(&visible_pattern_tiles, state.word_length);

    rsx! {
        div { class: "stack-lg",
            div { class: "stack-md",
                SectionIntro {
                    title: "Setup",
                    copy: "Choose the word length and optional starting letter once before you begin logging guesses.",
                }
                if !setup_notice.read().is_empty() {
                    p { class: "notice notice-error", "{setup_notice}" }
                }
                form {
                    class: "form-grid",
                    onsubmit: move |event| {
                        event.prevent_default();

                        match build_setup_state(
                            &form_text_value(&event, "word_length"),
                            &form_text_value(&event, "first_char"),
                        ) {
                            Ok(next_state) => {
                                guess_pattern_tiles.set(empty_pattern_tiles(next_state.word_length));
                                setup_notice.set(String::new());
                                guess_notice.set(String::new());
                                queue_recommendation_refresh(
                                    next_state,
                                    solver_state,
                                    recommendation_data,
                                    loading_signal,
                                    request_version,
                                );
                            }
                            Err(message) => setup_notice.set(message),
                        }
                    },
                    div { class: "field-row",
                        label { class: "field",
                            span { class: "field-label", "Word length" }
                            input {
                                class: "field-input",
                                name: "word_length",
                                r#type: "number",
                                min: "3",
                                max: "12",
                                placeholder: if state.word_length == 0 { "5" } else { "Try 5" },
                                required: true,
                                disabled: is_loading,
                            }
                            p { class: "field-help",
                                "Supports shorter and longer Wordle-style variants too."
                            }
                        }
                        label { class: "field",
                            span { class: "field-label", "Starting letter" }
                            input {
                                class: "field-input",
                                name: "first_char",
                                maxlength: 1,
                                placeholder: if state.first_char.is_empty() { "Optional" } else { "Any" },
                                disabled: is_loading,
                            }
                            p { class: "field-help", "Leave blank to search the full dictionary." }
                        }
                    }
                    div { class: "button-row",
                        button {
                            class: "button button-primary",
                            r#type: "submit",
                            disabled: is_loading,
                            BusyLabel {
                                is_loading,
                                idle: "Start solver",
                                busy: "Calculating...",
                            }
                        }
                        if state.word_length != 0 {
                            button {
                                class: "button button-secondary",
                                r#type: "button",
                                disabled: is_loading,
                                onclick: move |_| {
                                    reset_solver(solver_state, recommendation_data, loading_signal, request_version);
                                    guess_pattern_tiles.set(empty_pattern_tiles(0));
                                    setup_notice.set(String::new());
                                    guess_notice.set(String::new());
                                },
                                "Reset"
                            }
                        }
                    }
                }
            }

            div { class: "stack-md",
                SectionIntro {
                    title: "Record feedback",
                    copy: "After each guess, type the word and click each tile until it matches Wordle's feedback.",
                }
                div { class: "guide-grid",
                    div { class: "guide-card",
                        strong { "Feedback key" }
                        div { class: "legend",
                            span { class: "legend-chip status-miss", "Gray Miss" }
                            span { class: "legend-chip status-close", "Yellow Misplaced" }
                            span { class: "legend-chip status-hit", "Green Correct" }
                        }
                    }
                    div { class: "guide-card",
                        strong { "Example" }
                        p { class: "helper-text",
                            "For CRANE, click gray, yellow, gray, green, green from left to right."
                        }
                    }
                }

                if state.word_length == 0 {
                    p { class: "notice notice-info",
                        "Set up the puzzle first so the solver knows how long each word should be."
                    }
                } else if is_loading {
                    p { class: "notice notice-info",
                        span { class: "button-content",
                            span { class: "spinner", aria_hidden: "true" }
                            "Refreshing recommendations..."
                        }
                    }
                } else {
                    if !guess_notice.read().is_empty() {
                        p { class: "notice notice-error", "{guess_notice}" }
                    }
                    form {
                        class: "form-grid",
                        onsubmit: move |event| {
                            event.prevent_default();

                            let expected_length = solver_state.read().word_length;
                            match validate_guess_input(
                                &form_text_value(&event, "word"),
                                &form_text_value(&event, "pattern"),
                                expected_length,
                            ) {
                                Ok((word, pattern)) => {
                                    let mut next_state = solver_state.read().clone();
                                    next_state.steps.push((word, pattern));
                                    guess_pattern_tiles.set(empty_pattern_tiles(expected_length));
                                    guess_notice.set(String::new());
                                    queue_recommendation_refresh(
                                        next_state,
                                        solver_state,
                                        recommendation_data,
                                        loading_signal,
                                        request_version,
                                    );
                                }
                                Err(message) => guess_notice.set(message),
                            }
                        },
                        div { class: "field-row",
                            label { class: "field",
                                span { class: "field-label", "Played word" }
                                input {
                                    class: "field-input",
                                    name: "word",
                                    maxlength: state.word_length,
                                    placeholder: "Enter your guess",
                                    required: true,
                                    disabled: is_loading,
                                }
                            }
                            PatternPicker {
                                word_length: state.word_length,
                                is_loading,
                                pattern_tiles: guess_pattern_tiles,
                                notice: guess_notice,
                            }
                        }
                        div { class: "button-row",
                            button {
                                class: "button button-primary",
                                r#type: "submit",
                                disabled: is_loading || !is_pattern_ready,
                                BusyLabel {
                                    is_loading,
                                    idle: "Add guess",
                                    busy: "Calculating...",
                                }
                            }
                            if !state.steps.is_empty() {
                                button {
                                    class: "button button-ghost",
                                    r#type: "button",
                                    disabled: is_loading,
                                    onclick: move |_| {
                                        let mut next_state = solver_state.read().clone();
                                        next_state.steps.clear();
                                        guess_notice.set(String::new());
                                        queue_recommendation_refresh(
                                            next_state,
                                            solver_state,
                                            recommendation_data,
                                            loading_signal,
                                            request_version,
                                        );
                                    },
                                    "Clear history"
                                }
                            }
                        }
                    }
                }
            }

            div { class: "stack-md",
                SectionIntro {
                    title: "Attempt history",
                    copy: "Every recorded guess stays visible so you can review or remove it without losing track.",
                }
                if state.steps.is_empty() {
                    EmptyState {
                        title: "No guesses yet",
                        copy: "Once you add a guess, the history and ranked suggestions will update immediately.",
                    }
                } else {
                    div { class: "guess-list",
                        {
                            state
                                .steps
                                .iter()
                                .enumerate()
                                .map(|(index, (word, pattern))| {
                                    let guess_word = word.to_uppercase();
                                    let guess_pattern = pattern.clone();
                                    let guess_number = index + 1;
                                    rsx! {
                                        div { key: "{index}-{word}-{pattern}", class: "guess-card",
                                            div { class: "guess-top",
                                                div {
                                                    div { class: "guess-word", "{guess_word}" }
                                                    p { class: "guess-meta", "Guess #{guess_number}" }
                                                }
                                                button {
                                                    class: "button button-ghost",
                                                    r#type: "button",
                                                    disabled: is_loading,
                                                    onclick: move |_| {
                                                        let mut next_state = solver_state.read().clone();
                                                        next_state.steps.remove(index);
                                                        queue_recommendation_refresh(
                                                            next_state,
                                                            solver_state,
                                                            recommendation_data,
                                                            loading_signal,
                                                            request_version,
                                                        );
                                                    },
                                                    "Remove"
                                                }
                                            }
                                            div { class: "guess-pattern",
                                                {
                                                    guess_pattern
                                                        .chars()
                                                        .map(|value| {
                                                            rsx! {
                                                                span { class: pattern_tile_class(value), title: tile_title(value), "{value}" }
                                                            }
                                                        })
                                                }
                                            }
                                        }
                                    }
                                })
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Recommendations(
    state: SolverState,
    recommendation_data: RecommendationData,
    is_loading: bool,
) -> Element {
    if state.word_length == 0 {
        return rsx! {
            EmptyState {
                title: "Start with the puzzle setup",
                copy: "Pick the word length, optionally narrow by starting letter, and the ranked suggestions will appear here.",
            }
        };
    }

    if is_loading {
        return rsx! {
            div { class: "table-card loading-card",
                div { class: "loading-indicator",
                    span { class: "spinner spinner-lg", aria_hidden: "true" }
                    h2 { class: "table-title", "Calculating recommendations" }
                    p { class: "table-copy",
                        "Filtering candidates and ranking the strongest next guesses for the current constraints."
                    }
                }
            }
        };
    }

    let recommended_count = recommendation_data.recommended.len();
    let possible_count = recommendation_data.possible.len();

    rsx! {
        div { class: "results-metrics",
            SummaryStat {
                label: "Recommendations",
                value: recommended_count.to_string(),
            }
            SummaryStat { label: "Candidates", value: possible_count.to_string() }
            SummaryStat {
                label: "Current entropy",
                value: total_entropy_label(possible_count),
            }
        }
        div { class: "table-grid",
            div { class: "table-card stack-md",
                SectionIntro {
                    title: "Best next guesses",
                    copy: "Ranked by entropy so your next play reveals as much information as possible.",
                }
                WordleTable { words: recommendation_data.recommended.clone(), size: 8 }
            }
            if recommendation_data.possible.is_empty() {
                EmptyState {
                    title: "No matching candidates",
                    copy: "Those constraints eliminate every word in the dictionary. Check the latest pattern for a typo.",
                }
            } else {
                div { class: "table-card stack-md",
                    SectionIntro {
                        title: "Likely answers",
                        copy: "These words still satisfy every rule, sorted by frequency so the most plausible answers stay at the top.",
                    }
                    WordleTable { words: recommendation_data.possible.clone(), size: 8 }
                }
            }
        }
    }
}

#[component]
fn WordleTable(words: Vec<WordleEntity>, size: usize) -> Element {
    rsx! {
        if words.is_empty() {
            EmptyState {
                title: "No results yet",
                copy: "Try a broader setup or remove the latest guess to widen the search.",
            }
        } else {
            div { class: "table-scroll",
                table { class: "data-table",
                    thead {
                        tr {
                            th { "#" }
                            th { "Word" }
                            th { "Frequency" }
                            th { "Entropy" }
                        }
                    }
                    tbody {
                        {
                            words
                                .iter()
                                .take(size)
                                .enumerate()
                                .map(|(index, wordle_entity)| {
                                    let rank = index + 1;
                                    let word = wordle_entity.word.to_uppercase();
                                    rsx! {
                                        tr { key: "{index}-{wordle_entity.word}",
                                            td { class: "rank", "#{rank}" }
                                            td {
                                                div { class: "word-cell",
                                                    span { class: "word-pill", "{word}" }
                                                    if wordle_entity.is_candidate {
                                                        span { class: "candidate-badge", "live" }
                                                    }
                                                }
                                            }
                                            td { "{format_frequency(wordle_entity.frequency)}" }
                                            td { "{format_entropy(wordle_entity.entropy)}" }
                                        }
                                    }
                                })
                        }
                    }
                }
            }
        }
    }
}