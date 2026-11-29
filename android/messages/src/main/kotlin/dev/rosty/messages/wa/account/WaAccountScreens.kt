package dev.rosty.messages.wa.account

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import dev.rosty.design.chrome.ScaffoldSpec
import dev.rosty.design.chrome.ScreenLargeTitle
import dev.rosty.design.chrome.ScreenLazyPage
import dev.rosty.design.controls.CapsuleButton
import dev.rosty.design.controls.CapsuleStyle
import dev.rosty.design.icons.RostyIcon
import dev.rosty.design.icons.RostyIcons
import dev.rosty.design.list.InsetGroupedSection
import dev.rosty.design.list.ListRow
import dev.rosty.design.list.ListRowChevron
import dev.rosty.design.text.GlassTextField
import dev.rosty.design.theme.RostyText
import dev.rosty.design.theme.RostyTheme
import dev.rosty.design.theme.Spacing
import dev.rosty.messages.R
import dev.rosty.messages.inbox.RowAvatar
import dev.rosty.messages.theme.AccountMetrics
import dev.rosty.messages.ui.MessagesAvatar
import kotlinx.collections.immutable.ImmutableList
import kotlinx.collections.immutable.persistentListOf

/** Test tags of the account pages and sheets (E6-WA R7). */
object AccountTags {
    const val Blocklist = "wa-blocklist"
    const val Privacy = "wa-privacy"
    const val Profile = "wa-profile"
    const val Composer = "wa-status-composer"
    const val Audience = "wa-status-audience"
    const val Post = "wa-status-post"
    const val Viewers = "wa-status-viewers"
    const val HistoryRow = "wa-history-top"
    const val HistoryRetry = "wa-history-retry"
    const val MediaRetry = "wa-media-retry"
    const val GatewaySearch = "wa-search-gateway"

    fun blocked(jid: String) = "wa-blocked-$jid"

    fun privacy(category: String) = "wa-privacy-$category"

    fun audience(mode: String) = "wa-audience-$mode"
}

// ---- the blocklist

/** One blocked person as shown. */
@Immutable
data class BlockedRowUi(
    val jid: String,
    val alt: String?,
    val name: String,
    val detail: String?,
)

/** The blocklist page: the people I blocked, Unblock on each; a note while the list is read again. */
@Composable
fun BlocklistScreen(
    rows: ImmutableList<BlockedRowUi>,
    refreshing: Boolean,
    onUnblock: (BlockedRowUi) -> Unit,
    onBack: () -> Unit,
) {
    val title = stringResource(R.string.wa_blocked_title)
    ScreenLazyPage(
        title = title,
        onBack = onBack,
        modifier = Modifier.testTag(AccountTags.Blocklist),
        largeTitle = {
            // ScreenLazyPage leaves the status bar to the title block; the bar row belongs to the back button.
            Spacer(Modifier.statusBarsPadding())
            ScreenLargeTitle(title, top = ScaffoldSpec.BarHeight)
        },
    ) {
        item(key = "list") {
            InsetGroupedSection(
                Modifier.padding(top = Spacing.s),
                footer =
                    stringResource(
                        if (refreshing) R.string.wa_blocked_refreshing else R.string.wa_blocked_note,
                    ),
            ) {
                if (rows.isEmpty()) {
                    row { ListRow(title = stringResource(R.string.wa_blocked_none)) }
                }
                for (blocked in rows) {
                    row {
                        ListRow(
                            title = blocked.name,
                            secondary = blocked.detail,
                            modifier = Modifier.testTag(AccountTags.blocked(blocked.jid)),
                            leading = { MessagesAvatar(blocked.name, RowAvatar(colorKey = blocked.jid)) },
                            trailing = {
                                RostyText(
                                    stringResource(R.string.wa_unblock),
                                    style = RostyTheme.type.body,
                                    color = RostyTheme.colors.accent,
                                )
                            },
                            onClick = { onUnblock(blocked) },
                        )
                    }
                }
            }
        }
    }
}

// ---- privacy

/** One row of the privacy page: the setting, its current value, whether it can be changed here. */
@Immutable
data class PrivacyRowUi(
    val category: String,
    val title: String,
    val value: String,
    val locked: Boolean,
)

/** The privacy page: last seen and online, profile photo, about, groups, read receipts, and status. */
@Composable
fun PrivacyScreen(
    rows: ImmutableList<PrivacyRowUi>,
    statusAudience: String,
    seesLastSeen: Boolean,
    onPick: (PrivacyRowUi) -> Unit,
    onStatus: () -> Unit,
    onBlocked: () -> Unit,
    onBack: () -> Unit,
    loading: Boolean = false,
) {
    val title = stringResource(R.string.wa_privacy_title)
    ScreenLazyPage(
        title = title,
        onBack = onBack,
        modifier = Modifier.testTag(AccountTags.Privacy),
        largeTitle = {
            // ScreenLazyPage leaves the status bar to the title block; the bar row belongs to the back button.
            Spacer(Modifier.statusBarsPadding())
            ScreenLargeTitle(title, top = ScaffoldSpec.BarHeight)
        },
    ) {
        item(key = "who") {
            InsetGroupedSection(
                Modifier.padding(top = Spacing.s),
                header = stringResource(R.string.wa_privacy_who),
                footer =
                    stringResource(
                        if (seesLastSeen) R.string.wa_privacy_reciprocity else R.string.wa_privacy_hidden_note,
                    ),
            ) {
                if (rows.isEmpty()) {
                    row {
                        ListRow(
                            title =
                                stringResource(
                                    if (loading) R.string.conversation_loading else R.string.wa_privacy_offline,
                                ),
                        )
                    }
                }
                for (r in rows) {
                    row {
                        ListRow(
                            title = r.title,
                            meta = r.value,
                            modifier = Modifier.testTag(AccountTags.privacy(r.category)),
                            trailing = if (r.locked) null else ({ ListRowChevron() }),
                            onClick = { onPick(r) }.takeIf { !r.locked },
                        )
                    }
                }
            }
        }
        item(key = "status") {
            InsetGroupedSection(Modifier.padding(top = Spacing.sectionGap)) {
                row {
                    ListRow(
                        title = stringResource(R.string.wa_privacy_status),
                        meta = statusAudience,
                        trailing = { ListRowChevron() },
                        onClick = onStatus,
                    )
                }
                row {
                    ListRow(
                        title = stringResource(R.string.wa_blocked_title),
                        leading = { RostyIcon(RostyIcons.Block, null, tint = RostyTheme.colors.destructive) },
                        trailing = { ListRowChevron() },
                        onClick = onBlocked,
                    )
                }
            }
        }
    }
}

// ---- my profile

/** My profile as WhatsApp shows it to others. */
@Immutable
data class ProfileUi(
    val name: String,
    val about: String?,
    val number: String?,
    val jid: String?,
    val busy: Boolean = false,
)

/** My profile: the picture (set and remove), my name and my about. */
@Composable
fun ProfileScreen(
    state: ProfileUi,
    onPhoto: () -> Unit,
    onRemovePhoto: () -> Unit,
    onName: () -> Unit,
    onAbout: () -> Unit,
    onBack: () -> Unit,
) {
    ScreenLazyPage(
        title = stringResource(R.string.wa_profile_title),
        onBack = onBack,
        modifier = Modifier.testTag(AccountTags.Profile),
        largeTitle = {
            Spacer(Modifier.statusBarsPadding().height(ScaffoldSpec.BarHeight))
            Column(
                Modifier.fillMaxWidth().padding(horizontal = Spacing.gutter),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(Spacing.s),
            ) {
                MessagesAvatar(
                    state.name,
                    RowAvatar(waJid = state.jid, colorKey = state.jid.orEmpty()),
                    size = AccountMetrics.ProfileAvatar,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(Spacing.s)) {
                    CapsuleButton(
                        stringResource(R.string.wa_profile_photo_set),
                        onClick = onPhoto,
                        enabled = !state.busy,
                    )
                    CapsuleButton(
                        stringResource(R.string.wa_profile_photo_remove),
                        onClick = onRemovePhoto,
                        enabled = !state.busy,
                    )
                }
            }
        },
    ) {
        item(key = "fields") {
            InsetGroupedSection(
                Modifier.padding(top = Spacing.sectionGap),
                footer = stringResource(R.string.wa_profile_name_note),
            ) {
                row {
                    ListRow(
                        title = state.name.ifBlank { stringResource(R.string.wa_profile_no_name) },
                        secondary = stringResource(R.string.wa_profile_name),
                        trailing = { ListRowChevron() },
                        onClick = onName,
                    )
                }
                row {
                    ListRow(
                        title = state.about?.ifBlank { null } ?: stringResource(R.string.wa_profile_no_about),
                        secondary = stringResource(R.string.wa_profile_about),
                        titleMaxLines = 3,
                        trailing = { ListRowChevron() },
                        onClick = onAbout,
                    )
                }
                state.number?.let { n ->
                    row { ListRow(title = n, secondary = stringResource(R.string.wa_profile_number)) }
                }
            }
        }
    }
}

/** A text to edit in a sheet (my name, my about, a reply) with its button. */
@Composable
fun AccountTextContent(
    field: TextFieldState,
    hint: String,
    button: String,
    lines: Int,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
    note: String? = null,
) {
    // docs/design/layout.md, Sheets: content starts 16 dp (Spacing.l) below the grabber area.
    Column(
        modifier.fillMaxWidth().padding(
            start = Spacing.gutter,
            top = Spacing.l,
            end = Spacing.gutter,
            bottom = Spacing.l,
        ),
        verticalArrangement = Arrangement.spacedBy(Spacing.m),
    ) {
        GlassTextField(field, hint, Modifier.fillMaxWidth(), maxLines = lines)
        note?.let {
            RostyText(it, style = RostyTheme.type.footnote, color = RostyTheme.colors.labelSecondary)
        }
        CapsuleButton(button, onClick = onDone, style = CapsuleStyle.Filled, fillWidth = true)
    }
}

// ---- status: compose, audience, viewers

/** The text update being written: its colour, who sees it. */
@Immutable
data class StatusComposerUi(
    val background: Long,
    val colors: ImmutableList<Long>,
    val audience: String,
    val posting: Boolean = false,
)

/** A text update on its colour, the colour row, "Who sees it" and Post. */
@Composable
fun StatusComposerContent(
    state: StatusComposerUi,
    field: TextFieldState,
    onColor: (Long) -> Unit,
    onAudience: () -> Unit,
    onPost: () -> Unit,
    onPhotoOrVideo: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier.fillMaxWidth().padding(top = Spacing.l, bottom = Spacing.l).testTag(AccountTags.Composer),
        verticalArrangement = Arrangement.spacedBy(Spacing.m),
    ) {
        Box(
            Modifier
                .padding(horizontal = Spacing.gutter)
                .fillMaxWidth()
                .aspectRatio(AccountMetrics.STATUS_CARD_RATIO)
                .clip(RoundedCornerShape(AccountMetrics.CardRadius))
                .background(Color(state.background.toInt())),
            contentAlignment = Alignment.Center,
        ) {
            GlassTextField(
                field,
                stringResource(R.string.wa_status_text_hint),
                Modifier.fillMaxWidth().padding(Spacing.l),
                maxLines = AccountMetrics.STATUS_LINES,
            )
        }
        Row(
            Modifier.padding(horizontal = Spacing.gutter),
            horizontalArrangement = Arrangement.spacedBy(Spacing.s),
        ) {
            for (c in state.colors) {
                Box(
                    Modifier
                        .size(AccountMetrics.Swatch)
                        .clip(CircleShape)
                        .background(Color(c.toInt()))
                        .clickable(role = Role.RadioButton) { onColor(c) },
                    contentAlignment = Alignment.Center,
                ) {
                    if (c == state.background) {
                        RostyIcon(RostyIcons.Checkmark, null, tint = Color.White, size = AccountMetrics.SwatchCheck)
                    }
                }
            }
        }
        InsetGroupedSection {
            row {
                ListRow(
                    title = stringResource(R.string.wa_status_audience),
                    meta = state.audience,
                    modifier = Modifier.testTag(AccountTags.Audience),
                    trailing = { ListRowChevron() },
                    onClick = onAudience,
                )
            }
            row {
                ListRow(
                    title = stringResource(R.string.wa_status_photo_video),
                    leading = { RostyIcon(RostyIcons.Photo, null, tint = RostyTheme.colors.accent) },
                    onClick = onPhotoOrVideo,
                )
            }
        }
        CapsuleButton(
            stringResource(R.string.wa_status_post),
            onClick = onPost,
            enabled = !state.posting,
            style = CapsuleStyle.Filled,
            fillWidth = true,
            modifier = Modifier.padding(horizontal = Spacing.gutter).testTag(AccountTags.Post),
        )
    }
}

/** One audience choice. */
@Immutable
data class AudienceChoiceUi(
    val mode: String,
    val title: String,
    val detail: String?,
    val selected: Boolean,
)

/** Who sees my updates: my contacts, my contacts except..., only share with... (the last two pick people). */
@Composable
fun AudienceContent(
    choices: ImmutableList<AudienceChoiceUi>,
    onChoose: (AudienceChoiceUi) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier.fillMaxWidth().padding(top = Spacing.l, bottom = Spacing.l)) {
        InsetGroupedSection(footer = stringResource(R.string.wa_status_audience_note)) {
            for (c in choices) {
                row {
                    ListRow(
                        title = c.title,
                        secondary = c.detail,
                        modifier = Modifier.testTag(AccountTags.audience(c.mode)),
                        trailing =
                            if (c.selected) {
                                { RostyIcon(RostyIcons.Checkmark, null, tint = RostyTheme.colors.accent) }
                            } else {
                                null
                            },
                        onClick = { onChoose(c) },
                    )
                }
            }
        }
    }
}

/** One person who viewed my update. */
@Immutable
data class ViewerRowUi(
    val jid: String,
    val name: String,
    val time: String,
)

/** Who viewed my update, newest first. */
@Composable
fun StatusViewersContent(
    rows: ImmutableList<ViewerRowUi>?,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier
            .fillMaxWidth()
            .padding(top = Spacing.l, bottom = Spacing.l)
            .verticalScroll(rememberScrollState())
            .testTag(AccountTags.Viewers),
    ) {
        RostyText(
            when {
                rows == null -> stringResource(R.string.conversation_loading)
                rows.isEmpty() -> stringResource(R.string.wa_status_viewers_none)
                else -> pluralStringResource(R.plurals.wa_status_viewers_count, rows.size, rows.size)
            },
            modifier = Modifier.padding(horizontal = Spacing.gutter, vertical = Spacing.s),
            style = RostyTheme.type.subheadline,
            color = RostyTheme.colors.labelSecondary,
        )
        if (!rows.isNullOrEmpty()) {
            InsetGroupedSection {
                for (v in rows) {
                    row {
                        ListRow(
                            title = v.name,
                            meta = v.time,
                            leading = { MessagesAvatar(v.name, RowAvatar(waJid = v.jid, colorKey = v.jid)) },
                        )
                    }
                }
            }
        }
    }
}

// ---- the thread: older history and expired media

/** The row at the top of a thread while older history is read: `loading`, `asking`, `silent` or `start`. */
@Composable
fun HistoryTopRow(
    row: String,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val text =
        when (row) {
            "loading" -> stringResource(R.string.conversation_loading)
            "asking" -> stringResource(R.string.wa_history_asking)
            "silent" -> stringResource(R.string.wa_history_silent)
            "start" -> stringResource(R.string.wa_history_start)
            else -> return
        }
    Column(
        modifier
            .fillMaxWidth()
            .padding(
                horizontal = Spacing.gutter,
                vertical = Spacing.m,
            ).testTag(AccountTags.HistoryRow),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(Spacing.s),
    ) {
        RostyText(
            text,
            style = RostyTheme.type.footnote,
            color = RostyTheme.colors.labelSecondary,
            textAlign = TextAlign.Center,
        )
        if (row == "silent") {
            CapsuleButton(
                stringResource(R.string.wa_history_retry),
                onClick = onRetry,
                modifier = Modifier.testTag(AccountTags.HistoryRetry),
            )
        }
    }
}

/** The state of expired media under its bubble: asking the sender's phone, gone, failed (with Try Again). */
@Composable
fun MediaRetryNote(
    phase: String,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val text =
        when (phase) {
            "asking" -> stringResource(R.string.wa_media_asking)
            "gone" -> stringResource(R.string.wa_media_sender_gone)
            "failed" -> stringResource(R.string.wa_media_failed)
            "timed_out" -> stringResource(R.string.wa_media_timed_out)
            else -> return
        }
    Row(
        modifier.padding(Spacing.s).testTag(AccountTags.MediaRetry),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Spacing.s),
    ) {
        RostyIcon(
            if (phase == "asking") RostyIcons.Rotate else RostyIcons.Info,
            null,
            tint = RostyTheme.colors.labelSecondary,
            size = AccountMetrics.NoteGlyph,
        )
        RostyText(text, style = RostyTheme.type.footnote, color = RostyTheme.colors.labelSecondary)
        if (phase == "failed" || phase == "timed_out") {
            RostyText(
                stringResource(R.string.wa_history_retry),
                modifier = Modifier.clickable(role = Role.Button, onClick = onRetry),
                style = RostyTheme.type.footnote,
                color = RostyTheme.colors.accent,
            )
        }
    }
}

/** "Search on the gateway" under the phone's results (what the gateway still keeps), or its spinner. */
@Composable
fun GatewaySearchRow(
    loading: Boolean,
    onSearch: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier.fillMaxWidth().padding(Spacing.m).testTag(AccountTags.GatewaySearch),
        contentAlignment = Alignment.Center,
    ) {
        CapsuleButton(
            stringResource(if (loading) R.string.conversation_loading else R.string.wa_search_gateway),
            onClick = onSearch,
            enabled = !loading,
            icon = RostyIcons.Search,
        )
    }
}

/** The audiences offered, in WhatsApp's order. */
val AudienceModes = persistentListOf("contacts", "except", "only")
