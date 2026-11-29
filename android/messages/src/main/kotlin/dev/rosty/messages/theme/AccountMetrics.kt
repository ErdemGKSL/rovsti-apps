package dev.rosty.messages.theme

import androidx.compose.ui.unit.dp

/** Sizes of the account pages, the status composer and the thread's history and media notes (E6-WA R7). */
object AccountMetrics {
    /** My picture at the top of the profile page. */
    val ProfileAvatar = 96.dp

    /** A colour to pick for a text update, and its check. */
    val Swatch = 36.dp
    val SwatchCheck = 18.dp

    /** The corners of the text update being written. */
    val CardRadius = 20.dp

    /** The glyph of a note under a bubble. */
    val NoteGlyph = 14.dp

    /** The text update card: a little taller than wide. */
    const val STATUS_CARD_RATIO = 0.9f

    /** Lines of the text update field. */
    const val STATUS_LINES = 8

    /** The longest picture side sent as my profile picture (WhatsApp shows 640 px). */
    const val PICTURE_PX = 640

    /** JPEG quality of my profile picture and status photos' previews. */
    const val PICTURE_QUALITY = 85

    /** The colours a text update can sit on (WhatsApp's palette as `0xAARRGGBB`, as `rosty_core` lists them). */
    val STATUS_BACKGROUNDS =
        kotlinx.collections.immutable.persistentListOf(
            0xFF1E6E4FL,
            0xFF0B5394L,
            0xFF7B1FA2L,
            0xFFC2185BL,
            0xFFE65100L,
            0xFF5D4037L,
            0xFF37474FL,
            0xFF00838FL,
        )
}
