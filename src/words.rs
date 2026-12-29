//! The words of the parts.

/// What the parts themselves say. A program that is translated gives its own words to
/// [`ditto_theme`](crate::ditto_theme).
#[allow(missing_docs)]
pub trait DittoWords {
    fn add(&self) -> String {
        "Add".into()
    }
    fn add_tag(&self) -> String {
        "Add a tag".into()
    }
    fn apply(&self) -> String {
        "Apply".into()
    }
    fn back(&self) -> String {
        "Back".into()
    }
    fn browse(&self) -> String {
        "Choose…".into()
    }
    fn cancel(&self) -> String {
        "Cancel".into()
    }
    fn clear(&self) -> String {
        "Clear".into()
    }
    fn close(&self) -> String {
        "Close".into()
    }
    fn done(&self) -> String {
        "Done".into()
    }
    fn fold(&self) -> String {
        "Fold".into()
    }
    fn open(&self) -> String {
        "Open".into()
    }
    fn dock_left(&self) -> String {
        "Dock left".into()
    }
    fn dock_right(&self) -> String {
        "Dock right".into()
    }
    fn float(&self) -> String {
        "Float".into()
    }
    fn forward(&self) -> String {
        "Forward".into()
    }
    fn menu(&self) -> String {
        "Menu".into()
    }
    fn mixed(&self) -> String {
        "Mixed".into()
    }
    fn more(&self) -> String {
        "More".into()
    }
    fn none(&self) -> String {
        "None".into()
    }
    fn remove(&self) -> String {
        "Remove".into()
    }
    fn rename(&self) -> String {
        "Rename".into()
    }
    fn search(&self) -> String {
        "Search".into()
    }
    fn view(&self) -> String {
        "View".into()
    }
    fn loading(&self) -> String {
        "Loading".into()
    }
    fn load_from_file(&self) -> String {
        "Load from file…".into()
    }
    fn back_to_default(&self) -> String {
        "Back to the default".into()
    }
    fn nothing_by_that_name(&self) -> String {
        "Nothing by that name".into()
    }
    fn min(&self) -> String {
        "min".into()
    }
    fn max(&self) -> String {
        "max".into()
    }
    fn range(&self) -> String {
        "Range".into()
    }
    fn keep_proportions(&self) -> String {
        "Keep proportions".into()
    }
    fn proportions_kept(&self) -> String {
        "Proportions kept".into()
    }
    fn colour(&self) -> String {
        "Colour".into()
    }
    fn pick_from_screen(&self) -> String {
        "Pick a colour from the screen".into()
    }
    fn brightness(&self) -> String {
        "Strength and light".into()
    }
    fn hue(&self) -> String {
        "Hue".into()
    }
    fn opacity(&self) -> String {
        "Opacity".into()
    }
    fn not_a_colour(&self) -> String {
        "This is no colour".into()
    }
    fn press_keys(&self) -> String {
        "Press the keys".into()
    }
    /// The nine places of an anchor, row by row from the top left.
    fn anchors(&self) -> Vec<String> {
        [
            "Top left",
            "Top",
            "Top right",
            "Left",
            "Centred",
            "Right",
            "Bottom left",
            "Bottom",
            "Bottom right",
        ]
        .map(String::from)
        .into()
    }
    fn picked(&self) -> String {
        "Picked".into()
    }
    fn swap_views(&self) -> String {
        "Swap with the main view".into()
    }
    fn expand_view(&self) -> String {
        "Make this the main view".into()
    }
    fn move_it(&self) -> String {
        "Move".into()
    }
    fn retry(&self) -> String {
        "Try again".into()
    }
    fn stop(&self) -> String {
        "Stop".into()
    }
    fn working(&self) -> String {
        "Working".into()
    }
    fn earlier(&self) -> String {
        "Earlier".into()
    }
    fn dismiss(&self) -> String {
        "Dismiss".into()
    }
    fn dismiss_ended(&self) -> String {
        "Dismiss ended".into()
    }
    fn version(&self) -> String {
        "Version".into()
    }
    fn copy_about(&self) -> String {
        "Copy the name and version".into()
    }
    fn nothing_running(&self) -> String {
        "Nothing is running".into()
    }
    fn search_everything(&self) -> String {
        "Search commands and files".into()
    }
    fn chooses(&self) -> String {
        "choose".into()
    }
    fn runs(&self) -> String {
        "run".into()
    }
    fn closes(&self) -> String {
        "close".into()
    }
    fn ok(&self) -> String {
        "OK".into()
    }
    fn today(&self) -> String {
        "Today".into()
    }
    fn not_a_date(&self) -> String {
        "This is no date".into()
    }
    fn previous_month(&self) -> String {
        "The month before".into()
    }
    fn next_month(&self) -> String {
        "The month after".into()
    }
    fn previous_year(&self) -> String {
        "The year before".into()
    }
    fn next_year(&self) -> String {
        "The year after".into()
    }
    /// The months, cut short, from January.
    fn months(&self) -> Vec<String> {
        [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ]
        .map(String::from)
        .into()
    }
    /// The days of a week by their first letters, from Monday.
    fn weekdays(&self) -> Vec<String> {
        ["M", "T", "W", "T", "F", "S", "S"].map(String::from).into()
    }
    fn feedback(&self) -> String {
        "Give feedback".into()
    }
    fn feedback_kind(&self) -> String {
        "Type".into()
    }
    fn choose_kind(&self) -> String {
        "Choose a type first".into()
    }
    /// A bug, a feature request, a question, anything else.
    fn feedback_kinds(&self) -> Vec<String> {
        ["Bug", "Feature request", "Question", "General"]
            .map(String::from)
            .into()
    }
    /// What the words' field asks for, for each of `feedback_kinds`.
    fn feedback_asks(&self) -> Vec<String> {
        [
            "What went wrong, and what did you expect?",
            "What would you like to do?",
            "What would you like to know?",
            "What would you like to say?",
        ]
        .map(String::from)
        .into()
    }
    fn vibe(&self) -> String {
        "Vibe".into()
    }
    /// The faces from very unhappy to very happy, then confused.
    fn vibes(&self) -> Vec<String> {
        [
            "Very unhappy",
            "Unhappy",
            "Neutral",
            "Happy",
            "Very happy",
            "Confused",
        ]
        .map(String::from)
        .into()
    }
    fn another_emoji(&self) -> String {
        "Another emoji".into()
    }
    /// Over the files of a report.
    fn files_title(&self) -> String {
        "Files".into()
    }
    fn attach_files(&self) -> String {
        "Attach files".into()
    }
    fn too_big_to_send(&self) -> String {
        "Too big to send".into()
    }
    fn attach_document(&self) -> String {
        "Attach the document".into()
    }
    fn save_feedback(&self) -> String {
        "Save feedback".into()
    }
    fn submit_feedback(&self) -> String {
        "Submit feedback".into()
    }
    fn go_to(&self) -> String {
        "Go to".into()
    }
    fn file_order(&self) -> String {
        "In its own order".into()
    }
    fn all_columns(&self) -> String {
        "All columns".into()
    }
    fn new_tab(&self) -> String {
        "New tab".into()
    }
    fn open_documents(&self) -> String {
        "Open documents".into()
    }
    fn new_document(&self) -> String {
        "New".into()
    }
    fn close_others(&self) -> String {
        "Close others".into()
    }
    fn close_right(&self) -> String {
        "Close to the right".into()
    }
    fn copy_path(&self) -> String {
        "Copy path".into()
    }
    fn reveal(&self) -> String {
        "Show in the file manager".into()
    }
    fn home(&self) -> String {
        "Start".into()
    }
    fn undo(&self) -> String {
        "Undo".into()
    }
    fn redo(&self) -> String {
        "Redo".into()
    }
    fn undo_history(&self) -> String {
        "Undo history".into()
    }
    fn redo_history(&self) -> String {
        "Redo history".into()
    }
    fn minimise(&self) -> String {
        "Minimise".into()
    }
    fn maximise(&self) -> String {
        "Maximise".into()
    }
    fn put_back(&self) -> String {
        "Put back".into()
    }
    fn search_settings(&self) -> String {
        "Search settings".into()
    }
    fn reset_page(&self) -> String {
        "Restore defaults".into()
    }
    fn preferences(&self) -> String {
        "Preferences".into()
    }
    fn recent(&self) -> String {
        "Recent".into()
    }
    fn nothing_recent(&self) -> String {
        "Nothing opened yet".into()
    }
    fn find_it(&self) -> String {
        "Find it".into()
    }
    fn missing(&self, path: &str) -> String {
        format!("Missing: {path}")
    }
    fn how_many_buttons(&self) -> String {
        "How many buttons do you want?".into()
    }
    fn slick_or_clicky(&self) -> String {
        "Slick keeps the action bar to its tools. Clicky adds buttons for hide, isolate and delete."
            .into()
    }
    fn slick(&self) -> String {
        "Slick".into()
    }
    fn clicky(&self) -> String {
        "Clicky".into()
    }
    fn drop_to_open(&self) -> String {
        "Drop a file anywhere to open it".into()
    }
    fn choose_file(&self) -> String {
        "Choose a file".into()
    }
    fn save(&self) -> String {
        "Save".into()
    }
    fn choose_directory(&self) -> String {
        "Choose directory".into()
    }
    fn new_directory(&self) -> String {
        "New directory".into()
    }
    fn up_directory(&self) -> String {
        "Up a directory".into()
    }
    fn search_directory(&self) -> String {
        "Search this directory".into()
    }
    fn read_again(&self) -> String {
        "Read the directory again".into()
    }
    fn show_hidden_files(&self) -> String {
        "Show hidden files".into()
    }
    fn hide_hidden_files(&self) -> String {
        "Hide hidden files".into()
    }
    fn this_computer(&self) -> String {
        "This computer".into()
    }
    fn directory_or_file(&self) -> String {
        "A directory or file".into()
    }
    fn file_name(&self) -> String {
        "File name".into()
    }
    fn name_the_file(&self) -> String {
        "Name the file".into()
    }
    fn all_files(&self) -> String {
        "All files".into()
    }
    fn name(&self) -> String {
        "Name".into()
    }
    fn modified(&self) -> String {
        "Modified".into()
    }
    fn size(&self) -> String {
        "Size".into()
    }
    fn reading_directory(&self) -> String {
        "Reading the directory…".into()
    }
    fn empty_directory(&self) -> String {
        "This directory is empty".into()
    }
    fn only_hidden_files(&self) -> String {
        "Only hidden files are here".into()
    }
    fn keep_it(&self) -> String {
        "Keep it".into()
    }
    fn replace(&self) -> String {
        "Replace".into()
    }
    fn dont_ask_again(&self) -> String {
        "Don't ask again".into()
    }
    fn not_now(&self) -> String {
        "Not now".into()
    }
    fn guide(&self) -> String {
        "Guide".into()
    }
    fn view_cube(&self) -> String {
        "View cube".into()
    }
    /// The faces of the view cube: front, back, right, left, top, bottom.
    fn cube_faces(&self) -> Vec<String> {
        ["Front", "Back", "Right", "Left", "Top", "Bottom"]
            .map(String::from)
            .into()
    }
    fn already_there(&self, file: &str) -> String {
        format!("{file} is already there. Replace it?")
    }
    fn cannot_read(&self, directory: Option<&str>, why: &str) -> String {
        format!("{} can't be read: {why}", directory.unwrap_or("The drives"))
    }
    fn choose(&self, what: &str) -> String {
        format!("Choose {what}")
    }
    fn files(&self, count: usize) -> String {
        format!("{count} files")
    }
    fn is_outside(&self, path: &str, directory: &str) -> String {
        format!("{path} is outside {directory}")
    }
    fn no_path(&self, text: &str) -> String {
        format!("{text} is no path")
    }
    fn none_of_that_kind(&self, kinds: &str) -> String {
        format!("No {kinds} files here")
    }
    fn nothing_at(&self, path: &str) -> String {
        format!("There is no directory or file at {path}")
    }
    fn nothing_like(&self, name: &str) -> String {
        format!("Nothing here is named like “{name}”")
    }
    fn open_types(&self, program: &str, types: &str) -> String {
        format!("Make {program} open {types} files when you double-click them?")
    }
    fn open_them_with(&self, program: &str) -> String {
        format!("Open them with {program}")
    }
    fn besides(&self, what: &str) -> String {
        format!("Beside {what}")
    }
    fn close_named(&self, what: &str) -> String {
        format!("Close {what}")
    }
    fn back_to(&self, what: &str) -> String {
        format!("Back to {what}")
    }
    /// How many times as strong a light's colour is as its code says.
    fn intensity(&self) -> String {
        "Intensity".into()
    }
    fn not_a_light(&self) -> String {
        "Three numbers, or a colour".into()
    }
    fn jobs(&self, count: usize) -> String {
        format!("{count} jobs")
    }
    fn in_app(&self, app: &str) -> String {
        format!("in {app}")
    }
    fn unlink(&self, what: &str) -> String {
        format!("Unlink from {what}")
    }
    fn remove_named(&self, what: &str) -> String {
        format!("Remove {what}")
    }
    fn fold_named(&self, what: &str) -> String {
        format!("Fold {what}")
    }
    fn unfold(&self, what: &str) -> String {
        format!("Unfold {what}")
    }
    fn lock(&self, what: &str) -> String {
        format!("Lock {what}")
    }
    fn unlock(&self, what: &str) -> String {
        format!("Unlock {what}")
    }
    fn show(&self, what: &str) -> String {
        format!("Show {what}")
    }
    fn hide(&self, what: &str) -> String {
        format!("Hide {what}")
    }
    fn more_ways(&self, what: &str) -> String {
        let mut what = what.to_owned();
        if let Some(first) = what.chars().next() {
            what.replace_range(..first.len_utf8(), &first.to_lowercase().to_string());
        }
        format!("More ways to {what}")
    }
}

/// The words as the parts bring them.
#[derive(Clone, Copy, Debug, Default)]
pub struct English;

impl DittoWords for English {}
