//! Made-up content that stands in for everything the app will load.

/// Stands for the address of the bundled picture.
pub const PICTURE: &str = "example";

fn pick(list: &[&'static str], index: usize) -> &'static str {
    list[index % list.len()]
}

pub fn video(index: usize) -> &'static str {
    pick(
        &[
            "Example video title that is long enough to take two lines on a card",
            "Example video title",
            "Another example video title with a few more words",
            "Example live coding session, part one of three",
            "A shorter example title",
            "Example documentary about something quite interesting",
        ],
        index,
    )
}

pub fn channel(index: usize) -> &'static str {
    pick(
        &[
            "Example Channel",
            "Channel Two",
            "Sample Studio",
            "Demo Labs",
            "Another Channel",
            "Placeholder TV",
            "Test Pattern",
            "Sample Kitchen",
            "Example Tech",
            "Daily Demo",
        ],
        index,
    )
}

pub fn video_details(index: usize) -> &'static str {
    pick(
        &[
            "23K views · 3 hours ago",
            "1.3M views · 6 days ago",
            "108K views · 1 day ago",
            "4.2K views · 25 minutes ago",
            "560K views · 2 weeks ago",
        ],
        index,
    )
}

pub fn watching(index: usize) -> &'static str {
    pick(&["1.2K watching", "340 watching", "56K watching"], index)
}

pub fn file_size(index: usize) -> &'static str {
    pick(&["124 MB", "1.2 GB", "86 MB", "640 MB", "2.4 GB"], index)
}

pub fn duration(index: usize) -> &'static str {
    pick(
        &["12:57", "5:04", "1:20:46", "8:31", "24:10", "3:45"],
        index,
    )
}

pub fn short(index: usize) -> &'static str {
    pick(
        &[
            "Example Short title",
            "A Short with a longer example title",
            "Sample Short",
        ],
        index,
    )
}

pub fn song(index: usize) -> &'static str {
    pick(
        &[
            "Example Song",
            "Second Song",
            "Song Title (Example Remix)",
            "Another Track",
            "A longer example song title to show how it is cut off",
            "Interlude",
            "Closing Track",
        ],
        index,
    )
}

pub fn artist(index: usize) -> &'static str {
    pick(
        &[
            "Example Artist",
            "Sample Band",
            "Artist One, Artist Two",
            "The Placeholders",
            "Demo Duo",
        ],
        index,
    )
}

pub fn song_length(index: usize) -> &'static str {
    pick(&["3:45", "2:58", "4:12", "1:48", "6:07"], index)
}

pub fn collection(index: usize) -> &'static str {
    pick(
        &[
            "Example Playlist",
            "Easy Mix",
            "Example Album",
            "Focus Session",
            "Sample Hits",
            "Evening Example",
        ],
        index,
    )
}

pub fn folder(index: usize) -> &'static str {
    pick(&["Music", "Downloads", "Example folder"], index)
}

pub const BIOGRAPHY: &str = "An example biography. It says where the artist comes from, when they started, and what they are known for. It goes on for a while, with the names of a few albums and the people they worked with along the way. The whole text shows once it is pressed, and until then it is cut off after four lines, so the page stays easy to look through. This sentence is only here to make it longer than that.";
