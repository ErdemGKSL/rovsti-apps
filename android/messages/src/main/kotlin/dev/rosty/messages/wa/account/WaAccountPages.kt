package dev.rosty.messages.wa.account

import android.content.res.Resources
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import dev.rosty.core.getOrNull
import dev.rosty.core.model.wa.BlockedContact
import dev.rosty.core.model.wa.PrivacyPage
import dev.rosty.core.model.wa.ProfileChange
import dev.rosty.core.model.wa.WaIds
import dev.rosty.design.overlay.ActionSheetAction
import dev.rosty.design.overlay.ActionSheetEntry
import dev.rosty.design.overlay.Detent
import dev.rosty.design.overlay.LocalOverlay
import dev.rosty.design.overlay.OverlayController
import dev.rosty.design.overlay.SheetEntry
import dev.rosty.design.overlay.showToast
import dev.rosty.messages.MessagesContainer
import dev.rosty.messages.R
import dev.rosty.messages.wa.group.jpegOf
import dev.rosty.platform.identity.PhoneNumbers
import dev.rosty.wa.WaLinkState
import kotlinx.collections.immutable.persistentListOf
import kotlinx.collections.immutable.toImmutableList
import kotlinx.coroutines.launch

/** The words of a privacy row (category) and value, from `strings.xml`. */
fun privacyTitle(
    res: Resources,
    category: String,
): String =
    when (category) {
        "last" -> res.getString(R.string.wa_privacy_last)
        "online" -> res.getString(R.string.wa_privacy_online)
        "profile" -> res.getString(R.string.wa_privacy_profile)
        "status" -> res.getString(R.string.wa_privacy_about)
        "groupadd" -> res.getString(R.string.wa_privacy_groups)
        "readreceipts" -> res.getString(R.string.wa_privacy_receipts)
        else -> category
    }

fun privacyValue(
    res: Resources,
    category: String,
    value: String?,
): String =
    when (value) {
        "all" -> res.getString(if (category == "readreceipts") R.string.wa_privacy_on else R.string.wa_privacy_all)
        "contacts" -> res.getString(R.string.wa_privacy_contacts)
        "contact_blacklist" -> res.getString(R.string.wa_privacy_except)
        "none" -> res.getString(if (category == "readreceipts") R.string.wa_privacy_off else R.string.wa_privacy_nobody)
        "match_last_seen" -> res.getString(R.string.wa_privacy_same_as_last)
        else -> res.getString(R.string.wa_privacy_unknown)
    }

/** The rows of the privacy page in words. */
fun privacyRows(
    res: Resources,
    page: PrivacyPage?,
) = page
    ?.rows
    ?.map {
        PrivacyRowUi(
            it.category,
            privacyTitle(res, it.category),
            privacyValue(res, it.category, it.value),
            it.locked,
        )
    }.orEmpty()
    .toImmutableList()

/** The audience in words. */
fun audienceLabel(
    res: Resources,
    mode: String,
    count: Int,
): String =
    when (mode) {
        "except" -> {
            res.getString(R.string.wa_status_except) + " " +
                res.getQuantityString(R.plurals.wa_status_people, count, count)
        }

        "only" -> {
            res.getString(R.string.wa_status_only) + " " +
                res.getQuantityString(R.plurals.wa_status_people, count, count)
        }

        else -> {
            res.getString(R.string.wa_status_contacts)
        }
    }

/** One blocked person in words: the name by the rule, the readable number when it has one. */
suspend fun blockedRow(
    container: MessagesContainer,
    entry: BlockedContact,
): BlockedRowUi {
    val number = WaIds.number(entry.jid, entry.jidAlt)
    return BlockedRowUi(
        jid = entry.jid,
        alt = entry.jidAlt,
        name = container.names.sender(entry.jidAlt ?: entry.jid, null),
        detail = number?.let { PhoneNumbers.forReading(it, container.homeRegion) },
    )
}

/** Blocks or unblocks [jid] after a confirm; [done] hears whether WhatsApp said yes. */
fun OverlayController.confirmBlock(
    res: Resources,
    container: MessagesContainer,
    jid: String,
    alt: String?,
    name: String,
    block: Boolean,
    done: (Boolean) -> Unit = {},
) {
    val controller = this
    present(
        ActionSheetEntry(
            message =
                res.getString(if (block) R.string.wa_block_confirm else R.string.wa_unblock_confirm, name),
            actions =
                persistentListOf(
                    ActionSheetAction(
                        res.getString(if (block) R.string.wa_block else R.string.wa_unblock),
                        destructive = block,
                    ) {
                        container.scope.launch {
                            val ok = container.waAccount.setBlocked(jid, alt, block)
                            if (!ok) controller.showToast(res.getString(R.string.wa_block_failed))
                            done(ok)
                        }
                    },
                ),
            cancelLabel = res.getString(R.string.inbox_cancel),
        ),
    )
}

/** The blocklist page (E6-WA R7): the stored list at once, then WhatsApp's. */
@Composable
fun WaBlockedPage(
    container: MessagesContainer,
    onBack: () -> Unit,
) {
    val res = LocalResources.current
    val overlays = LocalOverlay.current
    var rows by remember {
        mutableStateOf<kotlinx.collections.immutable.ImmutableList<BlockedRowUi>>(
            persistentListOf(),
        )
    }
    var refreshing by remember { mutableStateOf(true) }
    var revision by remember { mutableStateOf(0) }
    LaunchedEffect(revision) {
        rows =
            container.waAccount
                .storedBlocked()
                .map { blockedRow(container, it) }
                .toImmutableList()
        if (revision == 0) {
            container.waAccount.refreshBlocked()?.let { list ->
                rows = list.map { blockedRow(container, it) }.toImmutableList()
            }
        }
        refreshing = false
    }
    BlocklistScreen(rows, refreshing, onUnblock = { row ->
        overlays.confirmBlock(res, container, row.jid, row.alt, row.name, block = false) { if (it) revision++ }
    }, onBack = onBack)
}

/** The privacy page (E6-WA R7): what was read last, then WhatsApp's; a pick changes one setting. */
@Composable
fun WaPrivacyPage(
    container: MessagesContainer,
    onBack: () -> Unit,
    onBlocked: () -> Unit,
) {
    val res = LocalResources.current
    val overlays = LocalOverlay.current
    val scope = rememberCoroutineScope()
    var page by remember { mutableStateOf<PrivacyPage?>(null) }
    var loading by remember { mutableStateOf(true) }
    var audience by remember { mutableStateOf(res.getString(R.string.wa_status_contacts)) }
    LaunchedEffect(Unit) {
        page = container.waAccount.storedPrivacy()
        val a = container.waAccount.audience()
        audience = audienceLabel(res, a.mode, a.jids.size)
        container.waAccount.refreshPrivacy()?.let { page = it }
        loading = false
    }
    PrivacyScreen(
        rows = privacyRows(res, page),
        statusAudience = audience,
        seesLastSeen = page?.seesLastSeen ?: true,
        loading = loading,
        onPick = { row ->
            val choices =
                page
                    ?.rows
                    ?.firstOrNull { it.category == row.category }
                    ?.choices
                    .orEmpty()
            overlays.present(
                ActionSheetEntry(
                    title = row.title,
                    actions =
                        choices
                            .map { value ->
                                ActionSheetAction(privacyValue(res, row.category, value)) {
                                    scope.launch {
                                        val next = container.waAccount.setPrivacy(row.category, value)
                                        if (next ==
                                            null
                                        ) {
                                            overlays.showToast(res.getString(R.string.wa_privacy_failed))
                                        } else {
                                            page =
                                                next
                                        }
                                    }
                                }
                            }.toImmutableList(),
                    cancelLabel = res.getString(R.string.inbox_cancel),
                ),
            )
        },
        onStatus = {
            overlays.presentAudience(res, container) { a -> audience = audienceLabel(res, a.mode, a.jids.size) }
        },
        onBlocked = onBlocked,
        onBack = onBack,
    )
}

/** Who sees my updates: the three choices; "except" and "only" keep the people already chosen. */
fun OverlayController.presentAudience(
    res: Resources,
    container: MessagesContainer,
    done: (dev.rosty.core.model.wa.Audience) -> Unit,
) {
    val controller = this
    present(
        SheetEntry(res.getString(R.string.wa_status_audience), persistentListOf(Detent.Medium)) {
            var current by remember {
                mutableStateOf(
                    dev.rosty.core.model.wa
                        .Audience(),
                )
            }
            LaunchedEffect(Unit) { current = container.waAccount.audience() }
            AudienceContent(
                AudienceModes
                    .map { mode ->
                        AudienceChoiceUi(
                            mode = mode,
                            title = audienceTitle(res, mode),
                            detail =
                                current.jids.size.takeIf { current.mode == mode && mode != "contacts" }?.let {
                                    res.getQuantityString(R.plurals.wa_status_people, it, it)
                                },
                            selected = current.mode == mode,
                        )
                    }.toImmutableList(),
                onChoose = { choice ->
                    container.scope.launch {
                        val wanted =
                            if (choice.mode == "contacts") {
                                dev.rosty.core.model.wa
                                    .Audience()
                            } else {
                                current.copy(mode = choice.mode)
                            }
                        val kept = container.waAccount.keepAudience(wanted)
                        if (kept != null) {
                            current = kept
                            done(kept)
                        } else {
                            controller.showToast(res.getString(R.string.wa_status_post_failed))
                        }
                    }
                },
            )
        },
    )
}

private fun audienceTitle(
    res: Resources,
    mode: String,
) = when (mode) {
    "except" -> res.getString(R.string.wa_status_except)
    "only" -> res.getString(R.string.wa_status_only)
    else -> res.getString(R.string.wa_status_contacts)
}

/** My profile page (E6-WA R7): my picture, name and about. */
@Composable
fun WaProfilePage(
    container: MessagesContainer,
    onBack: () -> Unit,
) {
    val res = LocalResources.current
    val context = LocalContext.current
    val overlays = LocalOverlay.current
    val scope = rememberCoroutineScope()
    val link by container.wa.linkState.collectAsState()
    val status = (link as? WaLinkState.Connected)?.status
    var state by remember {
        mutableStateOf(
            ProfileUi(
                name = status?.pushName.orEmpty(),
                about = null,
                number = WaIds.number(status?.ownJid)?.let { PhoneNumbers.forReading(it, container.homeRegion) },
                jid = status?.ownJid?.let(WaIds::bare),
            ),
        )
    }
    LaunchedEffect(Unit) {
        val own = state.jid ?: return@LaunchedEffect
        container.wa.gateway()?.refreshProfiles(listOf(own))?.getOrNull()?.firstOrNull()?.let {
            state = state.copy(about = it.about)
        }
    }

    fun save(
        change: ProfileChange,
        then: (ProfileUi) -> ProfileUi,
    ) {
        state = state.copy(busy = true)
        scope.launch {
            val ok = container.waAccount.setProfile(change)
            state = if (ok) then(state).copy(busy = false) else state.copy(busy = false)
            if (!ok) overlays.showToast(res.getString(R.string.wa_profile_failed))
        }
    }
    val pick =
        rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
            uri ?: return@rememberLauncherForActivityResult
            scope.launch { jpegOf(context, uri)?.let { save(ProfileChange("picture", jpegB64 = it)) { s -> s } } }
        }
    ProfileScreen(
        state = state,
        onPhoto = { pick.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) },
        onRemovePhoto = { save(ProfileChange("picture")) { it } },
        onName = {
            overlays.presentText(res, res.getString(R.string.wa_profile_name), state.name, 1) { text ->
                save(ProfileChange("name", name = text)) { it.copy(name = text) }
            }
        },
        onAbout = {
            overlays.presentText(
                res,
                res.getString(R.string.wa_profile_about),
                state.about.orEmpty(),
                ABOUT_LINES,
            ) { text ->
                save(ProfileChange("about", about = text)) { it.copy(about = text) }
            }
        },
        onBack = onBack,
    )
}

/** A text to edit in a sheet, then [done] with it. */
fun OverlayController.presentText(
    res: Resources,
    title: String,
    initial: String,
    lines: Int,
    done: (String) -> Unit,
) {
    val controller = this
    val field = TextFieldState(initial)
    present(
        SheetEntry(title, persistentListOf(Detent.Medium)) {
            AccountTextContent(field, title, res.getString(R.string.wa_profile_save), lines, onDone = {
                controller.dismissAll()
                done(field.text.toString().trim())
            })
        },
    )
}

private const val ABOUT_LINES = 4
