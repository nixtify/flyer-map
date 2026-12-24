//! What a Meldung may be: the app keeps to it before it sends, the server refuses what goes beyond.

/// Its text, in UTF-16 units (that is how the text field of a browser counts).
pub const MAX_TEXT: usize = 1_000;
/// The log that comes with it, in bytes: that is what the database pays for.
pub const MAX_LOG: usize = 200_000;
/// How many the server takes from one device a day. As many wait on a device without a network.
pub const PER_DEVICE: u32 = 5;
