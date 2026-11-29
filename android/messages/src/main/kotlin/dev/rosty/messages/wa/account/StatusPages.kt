package dev.rosty.messages.wa.account

import android.content.Context
import android.content.res.Resources
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import dev.rosty.core.getOrNull
import dev.rosty.core.model.wa.PostStatus
import dev.rosty.core.model.wa.StatusItem
import dev.rosty.design.overlay.ActionSheetAction
import dev.rosty.design.overlay.ActionSheetEntry
import dev.rosty.design.overlay.Detent
import dev.rosty.design.overlay.OverlayController
import dev.rosty.design.overlay.SheetEntry
import dev.rosty.design.overlay.showToast
import dev.rosty.messages.MessagesContainer
import dev.rosty.messages.R
import dev.rosty.messages.theme.AccountMetrics
import kotlinx.collections.immutable.ImmutableList
import kotlinx.collections.immutable.persistentListOf
import kotlinx.collections.immutable.toImmutableList
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * E6-WA R7: a new update of mine: a text on a colour, or a photo or a video, to the audience last chosen ("Who sees
 * it"). [posted] runs once WhatsApp took it (the feed reloads).
 */
fun OverlayController.presentStatusComposer(
    res: Resources,
    container: MessagesContainer,
    posted: () -> Unit,
) {
    val controller = this
    val field = TextFieldState()
    present(
        SheetEntry(res.getString(R.string.wa_status_new_update), persistentListOf(Detent.Large)) {
            val context = LocalContext.current
            var state by remember {
                val colors = AccountMetrics.STATUS_BACKGROUNDS
                mutableStateOf(StatusComposerUi(colors.first(), colors, ""))
            }
            LaunchedEffect(Unit) {
                val audience = container.waAccount.audience()
                state = state.copy(audience = audienceLabel(res, audience.mode, audience.jids.size))
            }

            fun post(update: PostStatus) {
                state = state.copy(posting = true)
                container.scope.launch {
                    val id = container.waAccount.post(update)
                    state = state.copy(posting = false)
                    val note = if (id != null) R.string.wa_status_posted else R.string.wa_status_post_failed
                    controller.showToast(res.getString(note))
                    if (id != null) {
                        controller.dismissAll()
                        posted()
                    }
                }
            }
            val pick =
                rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
                    uri ?: return@rememberLauncherForActivityResult
                    container.scope.launch {
                        val update = mediaUpdate(context, uri, field.text.toString().trim())
                        if (update == null) {
                            controller.showToast(res.getString(R.string.wa_status_post_failed))
                        } else {
                            post(update)
                        }
                    }
                }
            StatusComposerContent(
                state = state,
                field = field,
                onColor = { state = state.copy(background = it) },
                onAudience = {
                    controller.presentAudience(res, container) { audience ->
                        state = state.copy(audience = audienceLabel(res, audience.mode, audience.jids.size))
                    }
                },
                onPost = {
                    val text = field.text.toString().trim()
                    if (text.isNotEmpty()) post(PostStatus("text", text = text, backgroundArgb = state.background))
                },
                onPhotoOrVideo = {
                    pick.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageAndVideo))
                },
            )
        },
    )
}

/** A photo or a video picked for an update (with [caption]); null when it cannot be read or is too large. */
private suspend fun mediaUpdate(
    context: Context,
    uri: Uri,
    caption: String,
): PostStatus? =
    withContext(Dispatchers.IO) {
        runCatching {
            val resolver = context.contentResolver
            val mime = resolver.getType(uri) ?: return@runCatching null
            val bytes =
                resolver.openInputStream(uri)?.use { input ->
                    val out = java.io.ByteArrayOutputStream()
                    val buffer = ByteArray(COPY_BUFFER)
                    while (true) {
                        val n = input.read(buffer)
                        if (n < 0) break
                        out.write(buffer, 0, n)
                        if (out.size() > MAX_MEDIA_BYTES) return@runCatching null
                    }
                    out.toByteArray()
                } ?: return@runCatching null
            val video = mime.startsWith("video/")
            val seconds =
                if (video) {
                    MediaMetadataRetriever().run {
                        try {
                            setDataSource(context, uri)
                            val ms = extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull()
                            ms?.let { (it / MS_PER_S).toInt() }
                        } finally {
                            release()
                        }
                    }
                } else {
                    null
                }
            PostStatus(
                kind = if (video) "video" else "image",
                text = caption.ifEmpty { null },
                mediaB64 = Base64.encodeToString(bytes, Base64.NO_WRAP),
                mime = mime,
                seconds = seconds,
            )
        }.getOrNull()
    }

/** E6-WA R7: a reply to [item], sent to its author's chat. */
fun OverlayController.presentStatusReply(
    res: Resources,
    container: MessagesContainer,
    item: StatusItem,
) {
    val controller = this
    val field = TextFieldState()
    var entry: SheetEntry? = null
    entry =
        SheetEntry(res.getString(R.string.wa_status_reply), persistentListOf(Detent.Medium)) {
            val hint = res.getString(R.string.wa_status_reply_hint)
            AccountTextContent(field, hint, res.getString(R.string.wa_status_reply), REPLY_LINES, onDone = {
                val text = field.text.toString().trim()
                if (text.isNotEmpty()) {
                    entry?.let(controller::dismiss)
                    container.scope.launch {
                        val sent = container.waRemote.replyStatus(item.id, text) is dev.rosty.core.Outcome.Ok
                        val note = if (sent) R.string.wa_status_reply_sent else R.string.wa_status_reply_failed
                        controller.showToast(res.getString(note))
                    }
                }
            })
        }
    present(entry)
}

/** E6-WA R7: who viewed my update [item] ([ago]: "12 min ago"). */
fun OverlayController.presentStatusViewers(
    res: Resources,
    container: MessagesContainer,
    item: StatusItem,
    ago: (Long) -> String,
) {
    present(
        SheetEntry(res.getString(R.string.wa_status_viewers_title), persistentListOf(Detent.Medium, Detent.Large)) {
            var rows by remember { mutableStateOf<ImmutableList<ViewerRowUi>?>(null) }
            LaunchedEffect(item.id) {
                val viewers =
                    container.waRemote
                        .statusViewers(item.id)
                        .getOrNull()
                        .orEmpty()
                rows =
                    viewers
                        .sortedByDescending { it.viewedMs }
                        .map { viewer ->
                            ViewerRowUi(viewer.jid, container.names.sender(viewer.jid, null), ago(viewer.viewedMs))
                        }.toImmutableList()
            }
            StatusViewersContent(rows)
        },
    )
}

/** E6-WA R7: deletes my update [item] for everyone once confirmed; [deleted] runs when WhatsApp took it back. */
fun OverlayController.confirmStatusDelete(
    res: Resources,
    container: MessagesContainer,
    item: StatusItem,
    deleted: () -> Unit,
) {
    val controller = this
    present(
        ActionSheetEntry(
            message = res.getString(R.string.wa_status_delete_confirm),
            actions =
                persistentListOf(
                    ActionSheetAction(res.getString(R.string.wa_status_delete), destructive = true) {
                        container.scope.launch {
                            val ok = container.waRemote.revokeStatus(item.id) is dev.rosty.core.Outcome.Ok
                            val note = if (ok) R.string.wa_status_deleted else R.string.wa_status_delete_failed
                            controller.showToast(res.getString(note))
                            if (ok) deleted()
                        }
                    },
                ),
            cancelLabel = res.getString(R.string.inbox_cancel),
        ),
    )
}

private const val REPLY_LINES = 4
private const val COPY_BUFFER = 64 * 1024

/** The largest photo or video sent as an update (WhatsApp's own limit for status videos is about this). */
private const val MAX_MEDIA_BYTES = 16 * 1024 * 1024
private const val MS_PER_S = 1_000L
