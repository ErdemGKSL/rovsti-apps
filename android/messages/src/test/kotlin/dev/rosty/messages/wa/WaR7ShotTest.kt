package dev.rosty.messages.wa

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.onRoot
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import dev.rosty.core.model.wa.PrivacyPage
import dev.rosty.core.model.wa.PrivacyRow
import dev.rosty.core.model.wa.StatusItem
import dev.rosty.core.model.wa.StatusKind
import dev.rosty.core.model.wa.StatusMedia
import dev.rosty.design.overlay.Detent
import dev.rosty.design.overlay.OverlayController
import dev.rosty.design.overlay.OverlayHost
import dev.rosty.design.overlay.SheetEntry
import dev.rosty.design.theme.RostyTheme
import dev.rosty.messages.R
import dev.rosty.messages.conversation.BubbleMedia
import dev.rosty.messages.conversation.BubbleMediaKind
import dev.rosty.messages.conversation.ComposerMode
import dev.rosty.messages.conversation.ConversationActions
import dev.rosty.messages.conversation.ConversationItem
import dev.rosty.messages.conversation.ConversationSample
import dev.rosty.messages.conversation.ConversationScreen
import dev.rosty.messages.conversation.ConversationUi
import dev.rosty.messages.conversation.FindUi
import dev.rosty.messages.conversation.ToolsUi
import dev.rosty.messages.conversation.rememberToolLabels
import dev.rosty.messages.inbox.MessagesSectionUi
import dev.rosty.messages.inbox.RowAvatar
import dev.rosty.messages.inbox.SearchHitUi
import dev.rosty.messages.inbox.messagesSection
import dev.rosty.messages.inbox.rememberInboxStrings
import dev.rosty.messages.theme.AccountMetrics
import dev.rosty.messages.wa.account.AudienceChoiceUi
import dev.rosty.messages.wa.account.AudienceContent
import dev.rosty.messages.wa.account.BlockedRowUi
import dev.rosty.messages.wa.account.BlocklistScreen
import dev.rosty.messages.wa.account.HistoryTopRow
import dev.rosty.messages.wa.account.PrivacyScreen
import dev.rosty.messages.wa.account.ProfileScreen
import dev.rosty.messages.wa.account.ProfileUi
import dev.rosty.messages.wa.account.StatusComposerContent
import dev.rosty.messages.wa.account.StatusComposerUi
import dev.rosty.messages.wa.account.StatusViewersContent
import dev.rosty.messages.wa.account.ViewerRowUi
import dev.rosty.messages.wa.account.privacyRows
import dev.rosty.messages.wa.status.StatusPerson
import dev.rosty.messages.wa.status.StatusViewerActions
import dev.rosty.messages.wa.status.showStatusViewer
import dev.rosty.testing.ShotTest
import kotlinx.collections.immutable.persistentListOf
import kotlinx.collections.immutable.toImmutableList
import org.junit.Test
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/**
 * Screenshots of E6-WA R7, light and dark: the status viewer (a video, my update with its viewers and Delete), the
 * status composer with its audience, the viewers sheet, the blocklist, privacy and my profile, a thread's media
 * asking the sender's phone, the history rows, a blocked person's composer, the inbox's message results with
 * "Search on the Gateway", and find in a thread.
 */
@Config(sdk = [35])
class WaR7ShotTest : ShotTest() {
    private val options =
        RoborazziOptions(compareOptions = RoborazziOptions.CompareOptions(changeThreshold = CHANGE_THRESHOLD))
    private val res get() = RuntimeEnvironment.getApplication().resources

    /** Files are drawn as they are on disk: the fake loader's hue follows the path, which changes run to run. */
    override val imageProducer: (Any, Int, Int) -> android.graphics.Bitmap? = { data, w, h ->
        if (data is java.io.File && data.exists()) {
            android.graphics.BitmapFactory.decodeFile(data.path)
        } else {
            dev.rosty.testing.gradientImage(data, w, h)
        }
    }
    private val picture by lazy { ConversationSample.picture(RuntimeEnvironment.getApplication().cacheDir) }

    private fun snap(
        name: String,
        content: @Composable (OverlayController) -> Unit,
    ) {
        for (dark in listOf(false, true)) {
            val overlays = OverlayController()
            composeFrame(dark = dark) { OverlayHost(overlays) { content(overlays) } }
            advance(1_800)
            compose.onRoot().captureRoboImage(
                filePath = "screenshots/$name-${if (dark) "dark" else "light"}.png",
                roborazziOptions = options,
            )
        }
    }

    /** A page under a sheet that [present] opens once. */
    @Composable
    private fun Sheet(
        overlays: OverlayController,
        title: String,
        detent: Detent = Detent.Medium,
        body: @Composable () -> Unit,
    ) {
        Box(Modifier.fillMaxSize().background(RostyTheme.colors.page))
        LaunchedEffect(Unit) { overlays.present(SheetEntry(title, persistentListOf(detent)) { body() }) }
    }

    // ---- status

    private fun item(
        id: String,
        kind: StatusKind,
        text: String? = null,
        fromMe: Boolean = false,
        views: Int? = null,
        media: StatusMedia? = null,
    ) = StatusItem(
        id = id,
        author = if (fromMe) StatusPerson.MINE else ADA,
        fromMe = fromMe,
        timestampMs = NOW - 20 * 60_000,
        kind = kind,
        text = text,
        backgroundArgb = AccountMetrics.STATUS_BACKGROUNDS[1],
        media = media,
        views = views,
        revocable = fromMe,
    )

    @Composable
    private fun viewer(
        overlays: OverlayController,
        person: StatusPerson,
    ) {
        Box(Modifier.fillMaxSize())
        val words = rememberStatusViewerWords(rememberStatusWords()) { NOW }
        LaunchedEffect(Unit) {
            overlays.showStatusViewer(
                persistentListOf(person),
                0,
                words,
                StatusViewerActions(
                    // The preview only: the video itself is still downloading.
                    picture = { _, thumbnail -> picture.takeIf { thumbnail } },
                    onViewed = {},
                    onMessage = {},
                    onReply = {},
                    onViewers = {},
                    onDelete = {},
                ),
            )
        }
    }

    @Test fun aVideoUpdatePlaysInTheViewer() =
        snap("wa-r7-status-video") { overlays ->
            viewer(
                overlays,
                StatusPerson(
                    ADA,
                    "Ada Lovelace",
                    RowAvatar(colorKey = ADA),
                    mine = false,
                    items =
                        persistentListOf(
                            item(
                                "v1",
                                StatusKind.Video,
                                "Sahilde akşam",
                                media = StatusMedia("video/mp4", 1_000, seconds = 14, thumbnail = true),
                            ),
                        ),
                    time = "20 min ago",
                ),
            )
        }

    @Test fun myUpdateShowsItsViewersAndDelete() =
        snap("wa-r7-status-mine") { overlays ->
            viewer(
                overlays,
                StatusPerson(
                    StatusPerson.MINE,
                    res.getString(R.string.wa_status_my),
                    RowAvatar(colorKey = "me"),
                    mine = true,
                    items =
                        persistentListOf(
                            item("m1", StatusKind.Text, "Cumartesi pazarda görüşürüz!", fromMe = true, views = 3),
                        ),
                    time = "20 min ago",
                ),
            )
        }

    @Test fun theStatusComposer() =
        snap("wa-r7-status-composer") { overlays ->
            Sheet(overlays, res.getString(R.string.wa_status_new_update), Detent.Large) {
                StatusComposerContent(
                    state =
                        StatusComposerUi(
                            AccountMetrics.STATUS_BACKGROUNDS[2],
                            AccountMetrics.STATUS_BACKGROUNDS,
                            res.getString(R.string.wa_status_except) + " " +
                                res.getQuantityString(R.plurals.wa_status_people, 2, 2),
                        ),
                    field = remember { TextFieldState("Bugün hava çok güzel ☀️") },
                    onColor = {},
                    onAudience = {},
                    onPost = {},
                    onPhotoOrVideo = {},
                )
            }
        }

    @Test fun theStatusAudience() =
        snap("wa-r7-status-audience") { overlays ->
            Sheet(overlays, res.getString(R.string.wa_status_audience)) {
                AudienceContent(
                    persistentListOf(
                        AudienceChoiceUi("contacts", res.getString(R.string.wa_status_contacts), null, false),
                        AudienceChoiceUi(
                            "except",
                            res.getString(R.string.wa_status_except),
                            res.getQuantityString(R.plurals.wa_status_people, 2, 2),
                            true,
                        ),
                        AudienceChoiceUi("only", res.getString(R.string.wa_status_only), null, false),
                    ),
                    onChoose = {},
                )
            }
        }

    @Test fun whoViewedMyUpdate() =
        snap("wa-r7-status-viewers") { overlays ->
            Sheet(overlays, res.getString(R.string.wa_status_viewers_title)) {
                StatusViewersContent(
                    persistentListOf(
                        ViewerRowUi(ADA, "Ada Lovelace", "2 min ago"),
                        ViewerRowUi(BEN, "Ben", "14 min ago"),
                        // Known only by LID: the WhatsApp name.
                        ViewerRowUi(CEM_LID, "Cem", "18:02"),
                    ),
                )
            }
        }

    // ---- account

    @Test fun theBlocklist() =
        snap("wa-r7-blocklist") {
            BlocklistScreen(
                rows =
                    persistentListOf(
                        BlockedRowUi(BEN, null, "Ben", "+1 000 000 0082"),
                        BlockedRowUi(CEM_LID, null, "Cem", null),
                        BlockedRowUi(DEN, null, "Deniz Yıldırım-Karaosmanoğlu", "+1 000 000 0084"),
                    ),
                refreshing = false,
                onUnblock = {},
                onBack = {},
            )
        }

    @Test fun privacyWithMyLastSeenHidden() =
        snap("wa-r7-privacy") {
            val page =
                PrivacyPage(
                    rows =
                        listOf(
                            PrivacyRow("last", "none"),
                            PrivacyRow("online", "match_last_seen"),
                            PrivacyRow("profile", "contacts"),
                            PrivacyRow("status", "contact_blacklist"),
                            PrivacyRow("groupadd", "all"),
                            PrivacyRow("readreceipts", "all"),
                        ),
                    seesLastSeen = false,
                )
            PrivacyScreen(
                rows = privacyRows(res, page),
                statusAudience = res.getString(R.string.wa_status_contacts),
                seesLastSeen = false,
                onPick = {},
                onStatus = {},
                onBlocked = {},
                onBack = {},
            )
        }

    @Test fun myProfile() =
        snap("wa-r7-profile") {
            ProfileScreen(
                state = ProfileUi("Erdem", "Müsaitim · Available", "+1 000 000 0080", ME),
                onPhoto = {},
                onRemovePhoto = {},
                onName = {},
                onAbout = {},
                onBack = {},
            )
        }

    // ---- the thread

    private fun thread(
        state: ConversationUi,
        historyRow: (@Composable () -> Unit)? = null,
        tools: ToolsUi = ToolsUi(),
    ): @Composable (OverlayController) -> Unit =
        {
            ConversationScreen(
                state = state,
                composer = rememberTextFieldState(),
                listState = rememberLazyListState(),
                actions =
                    remember {
                        ConversationActions(
                            onBack = {},
                            onSend = {},
                            onLoadOlder = {},
                            menuFor = { persistentListOf() },
                            historyRow = historyRow,
                        )
                    },
                sendLabel = "Send",
                olderLabel = "Load Earlier",
                tools = tools,
                labels = rememberToolLabels(),
            )
        }

    private fun sample() = ConversationSample.state(picture).copy(title = "Ada Lovelace", subtitle = null)

    /** The start of a short chat: the history row sits above its first day, below the bar. */
    private fun oldest() = sample().let { it.copy(items = it.items.drop(4).toImmutableList(), hasOlder = false) }

    @Test fun mediaAsksTheSendersPhone() =
        snap(
            "wa-r7-media-asking",
            thread(
                sample().let { s ->
                    s.copy(
                        items =
                            s.items
                                .map { row ->
                                    val bubble = (row as? ConversationItem.Bubble)?.bubble
                                    if (bubble != null && bubble.media.isNotEmpty()) {
                                        ConversationItem.Bubble(
                                            bubble.copy(
                                                media =
                                                    persistentListOf(
                                                        BubbleMedia(
                                                            null,
                                                            "Photo",
                                                            isImage = true,
                                                            aspect = 4f / 3f,
                                                            kind = BubbleMediaKind.Picture,
                                                            detail = res.getString(R.string.wa_media_asking),
                                                            busy = true,
                                                        ),
                                                    ),
                                            ),
                                        )
                                    } else {
                                        row
                                    }
                                }.toImmutableList(),
                    )
                },
            ),
        )

    @Test fun historyIsAskedFromMyPhone() =
        snap(
            "wa-r7-history-asking",
            thread(oldest(), historyRow = { HistoryTopRow("asking", onRetry = {}) }),
        )

    @Test fun theStartOfTheChat() =
        snap(
            "wa-r7-history-start",
            thread(oldest(), historyRow = { HistoryTopRow("start", onRetry = {}) }),
        )

    @Test fun myPhoneDidNotAnswer() =
        snap(
            "wa-r7-history-silent",
            thread(oldest(), historyRow = { HistoryTopRow("silent", onRetry = {}) }),
        )

    @Test fun aBlockedPersonsComposer() =
        snap(
            "wa-r7-blocked-composer",
            thread(
                sample().copy(
                    composer = ComposerMode.ReadOnly(res.getString(R.string.wa_blocked_composer), tappable = true),
                ),
            ),
        )

    @Test fun findInAThread() =
        snap(
            "wa-r7-thread-find",
            thread(sample(), tools = ToolsUi(find = FindUi("tickets", position = 0, count = 1, oldest = false))),
        )

    // ---- the inbox search

    @Test fun messageResultsWithTheGatewayOffer() =
        snap("wa-r7-search-results") {
            val strings = rememberInboxStrings()

            fun hit(
                key: String,
                title: String,
                snippet: String,
                term: String,
            ) = SearchHitUi(
                key = key,
                title = title,
                avatar = RowAvatar(colorKey = key),
                time = "Yesterday",
                snippet = snippet,
                highlightStart = snippet.indexOf(term),
                highlightEnd = snippet.indexOf(term) + term.length,
                route =
                    dev.rosty.messages.MessagesRoute
                        .WaThread(ADA),
            )
            LazyColumn(Modifier.fillMaxSize().background(RostyTheme.colors.page).statusBarsPadding()) {
                messagesSection(
                    MessagesSectionUi(
                        persistentListOf(
                            hit("wa:a/1", "Ada Lovelace", "Biletleri ben getiririm, istasyonda buluşalım", "Biletleri"),
                            hit(
                                "wa:g/2",
                                "Mahalle Dayanışma",
                                "…cumartesi için bilet 🎟️ ayırdım, kim geliyor?",
                                "bilet",
                            ),
                            hit("wa:b/3", "Ben", "The ticket office opens at nine", "ticket"),
                        ),
                        count = 3,
                        partial = false,
                        smsMissing = false,
                        gatewayOffered = true,
                    ),
                    strings,
                ) {}
            }
        }

    private companion object {
        const val NOW = 1_780_000_000_000L
        const val ME = "100000000080@s.whatsapp.net"
        const val ADA = "100000000081@s.whatsapp.net"
        const val BEN = "100000000082@s.whatsapp.net"
        const val CEM_LID = "100000000083@lid"
        const val DEN = "100000000084@s.whatsapp.net"
    }
}
