package dev.rosty.core.ops

import dev.rosty.core.NativeRustCore
import dev.rosty.core.Outcome
import dev.rosty.core.RustCore
import dev.rosty.core.call
import dev.rosty.core.model.core.Empty
import dev.rosty.core.model.people.PeopleSyncBundleAnswer
import dev.rosty.core.model.people.PeopleSyncBundleBody
import dev.rosty.core.model.people.PeopleSyncJobBody
import dev.rosty.core.model.people.PeopleSyncStartAnswer
import dev.rosty.core.model.people.PeopleSyncStartBody
import dev.rosty.core.model.people.PeopleSyncStatusAnswer
import dev.rosty.core.model.people.PeopleSyncStatusBody
import dev.rosty.core.model.wa.AvatarsPlanAnswer
import dev.rosty.core.model.wa.AvatarsPlanRequest
import dev.rosty.core.model.wa.BytesAnswer
import dev.rosty.core.model.wa.CallIdBody
import dev.rosty.core.model.wa.CallMuteBody
import dev.rosty.core.model.wa.CallStarted
import dev.rosty.core.model.wa.CallSummary
import dev.rosty.core.model.wa.ChatAction
import dev.rosty.core.model.wa.ChatState
import dev.rosty.core.model.wa.ChatSummary
import dev.rosty.core.model.wa.CreateInstance
import dev.rosty.core.model.wa.CreatedInstance
import dev.rosty.core.model.wa.DeleteForMe
import dev.rosty.core.model.wa.EditMessage
import dev.rosty.core.model.wa.ForwardMessage
import dev.rosty.core.model.wa.GroupInfo
import dev.rosty.core.model.wa.HandleAnswer
import dev.rosty.core.model.wa.HeaderPresence
import dev.rosty.core.model.wa.IdBody
import dev.rosty.core.model.wa.IdentityMappingsAnswer
import dev.rosty.core.model.wa.IdentityMappingsBody
import dev.rosty.core.model.wa.IdsBody
import dev.rosty.core.model.wa.InstanceStatus
import dev.rosty.core.model.wa.IssuedKey
import dev.rosty.core.model.wa.JidBody
import dev.rosty.core.model.wa.JidsBody
import dev.rosty.core.model.wa.KeyIdBody
import dev.rosty.core.model.wa.KeyInfo
import dev.rosty.core.model.wa.LabelBody
import dev.rosty.core.model.wa.LinkFindAnswer
import dev.rosty.core.model.wa.LinkFindRequest
import dev.rosty.core.model.wa.LinkMeta
import dev.rosty.core.model.wa.LinkParseRequest
import dev.rosty.core.model.wa.LinkReadAnswer
import dev.rosty.core.model.wa.LinkReadRequest
import dev.rosty.core.model.wa.LinkRequest
import dev.rosty.core.model.wa.LinkWriteRequest
import dev.rosty.core.model.wa.MarkRead
import dev.rosty.core.model.wa.MentionEncodeRequest
import dev.rosty.core.model.wa.MentionEncoded
import dev.rosty.core.model.wa.MentionQueryAnswer
import dev.rosty.core.model.wa.MentionQueryRequest
import dev.rosty.core.model.wa.MessageIdBody
import dev.rosty.core.model.wa.MessageReceipts
import dev.rosty.core.model.wa.MessageReceiptsRequest
import dev.rosty.core.model.wa.MessagesBody
import dev.rosty.core.model.wa.PictureAnswer
import dev.rosty.core.model.wa.PictureBody
import dev.rosty.core.model.wa.PlaceCallBody
import dev.rosty.core.model.wa.PlaceView
import dev.rosty.core.model.wa.PlaceViewRequest
import dev.rosty.core.model.wa.PollCheckAnswer
import dev.rosty.core.model.wa.PollCheckRequest
import dev.rosty.core.model.wa.PollView
import dev.rosty.core.model.wa.PollViewRequest
import dev.rosty.core.model.wa.PollVote
import dev.rosty.core.model.wa.PresenceBody
import dev.rosty.core.model.wa.PresenceViewRequest
import dev.rosty.core.model.wa.PushParseAnswer
import dev.rosty.core.model.wa.PushParseRequest
import dev.rosty.core.model.wa.PushRegistration
import dev.rosty.core.model.wa.ReceiptSectionsAnswer
import dev.rosty.core.model.wa.ReceiptSectionsRequest
import dev.rosty.core.model.wa.RevokeMessage
import dev.rosty.core.model.wa.RichChat
import dev.rosty.core.model.wa.RichMessage
import dev.rosty.core.model.wa.ScheduleText
import dev.rosty.core.model.wa.ScheduledText
import dev.rosty.core.model.wa.SendMediaBody
import dev.rosty.core.model.wa.SendMediaWithBody
import dev.rosty.core.model.wa.SendReaction
import dev.rosty.core.model.wa.SendRich
import dev.rosty.core.model.wa.SendText
import dev.rosty.core.model.wa.Sent
import dev.rosty.core.model.wa.SettingsApplyAnswer
import dev.rosty.core.model.wa.SettingsApplyRequest
import dev.rosty.core.model.wa.StarMessage
import dev.rosty.core.model.wa.StartEventsBody
import dev.rosty.core.model.wa.StaticMap
import dev.rosty.core.model.wa.StaticMapRequest
import dev.rosty.core.model.wa.StatusList
import dev.rosty.core.model.wa.VcardBuildAnswer
import dev.rosty.core.model.wa.VcardBuildRequest
import dev.rosty.core.model.wa.VcardParseAnswer
import dev.rosty.core.model.wa.VcardParseRequest
import dev.rosty.core.model.wa.WaMessage
import dev.rosty.core.model.wa.WaNamesAnswer
import dev.rosty.core.model.wa.WaNamesRequest
import dev.rosty.core.model.wa.WaOpenRequest
import dev.rosty.core.model.wa.WaProfile
import dev.rosty.core.model.wa.WaTargetAnswer
import dev.rosty.core.model.wa.WaTargetRequest
import dev.rosty.core.model.wa.WaUser
import dev.rosty.core.model.wa.WithHandle
import dev.rosty.core.model.wa.WithHandleSerializer
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer

/**
 * The JSON ops of the WhatsApp gateway (E2.14). Every method but the pure ones at the end takes the `handle` of a
 * gateway opened with [open]; most callers use [WaGateway] instead of this raw facade. Failures: `RustError.Network`,
 * `Auth` (the key is wrong or revoked), `Invalid` (the gateway's own sentence, `detail.code` its error code) and
 * `Parse`.
 */
interface WaOps {
    /** Creates an instance and starts linking; needs no key, the answer carries the first connect key. */
    suspend fun createInstance(
        handle: Long,
        req: CreateInstance,
    ): Outcome<CreatedInstance>

    /** The instance: its link state and own number. */
    suspend fun status(handle: Long): Outcome<InstanceStatus>

    /** Starts linking again after the account logged out. */
    suspend fun relink(
        handle: Long,
        link: LinkRequest,
    ): Outcome<Empty>

    /** Deletes the instance on the gateway. */
    suspend fun deleteInstance(handle: Long): Outcome<Empty>

    /** Mints a connect key for another app; the plain key is only in this answer. */
    suspend fun mintKey(
        handle: Long,
        label: String,
    ): Outcome<IssuedKey>

    /** The connect keys of the instance. */
    suspend fun keys(handle: Long): Outcome<List<KeyInfo>>

    /** Revokes a connect key. */
    suspend fun revokeKey(
        handle: Long,
        keyId: String,
    ): Outcome<Empty>

    /** Registers the FCM token the gateway wakes this app with. */
    suspend fun registerPush(
        handle: Long,
        req: PushRegistration,
    ): Outcome<Empty>

    /** The chats, newest first. */
    suspend fun chats(handle: Long): Outcome<List<ChatSummary>>

    /** The chats with picture id, push name, archive, pin and mute state. */
    suspend fun chatsWithMeta(handle: Long): Outcome<List<RichChat>>

    /** A page of a chat, newest first; [beforeMs] pages back. */
    suspend fun messages(
        handle: Long,
        chat: String,
        beforeMs: Long? = null,
        limit: Int? = null,
    ): Outcome<List<WaMessage>>

    /** Like [messages], with reply, ticks, edit, media details. */
    suspend fun messagesWithMeta(
        handle: Long,
        chat: String,
        beforeMs: Long? = null,
        limit: Int? = null,
    ): Outcome<List<RichMessage>>

    /** Sends a text, optionally as a reply. */
    suspend fun sendText(
        handle: Long,
        req: SendText,
    ): Outcome<Sent>

    /** Has the gateway send a text at a time. */
    suspend fun scheduleText(
        handle: Long,
        req: ScheduleText,
    ): Outcome<ScheduledText>

    /** Pending scheduled texts plus those finished in the last 7 days. */
    suspend fun scheduled(handle: Long): Outcome<List<ScheduledText>>

    /** Cancels a pending scheduled text. */
    suspend fun cancelScheduled(
        handle: Long,
        scheduledId: String,
    ): Outcome<Empty>

    /** Sends a photo, video, voice note, document or sticker. */
    suspend fun sendMedia(
        handle: Long,
        body: SendMediaBody,
    ): Outcome<Sent>

    /** Like [sendMedia], as a reply or with a file name, duration or voice-note flag. */
    suspend fun sendMediaWith(
        handle: Long,
        body: SendMediaWithBody,
    ): Outcome<Sent>

    /** Downloads the media of a message (large ones as a temp file). */
    suspend fun media(
        handle: Long,
        messageId: String,
    ): Outcome<BytesAnswer>

    /** The preview image that came with a message. */
    suspend fun thumbnail(
        handle: Long,
        messageId: String,
    ): Outcome<BytesAnswer>

    /** Reacts to a message. */
    suspend fun react(
        handle: Long,
        req: SendReaction,
    ): Outcome<Empty>

    /** Read receipts. */
    suspend fun markRead(
        handle: Long,
        req: MarkRead,
    ): Outcome<Empty>

    /** Played receipts for voice and video notes. */
    suspend fun markPlayed(
        handle: Long,
        req: MarkRead,
    ): Outcome<Empty>

    /** Whether this account shows as online. */
    suspend fun setPresence(
        handle: Long,
        available: Boolean,
    ): Outcome<Empty>

    /** Starts presence updates for a contact. */
    suspend fun subscribePresence(
        handle: Long,
        jid: String,
    ): Outcome<Empty>

    /** Typing and recording indicators. */
    suspend fun chatState(
        handle: Long,
        req: ChatState,
    ): Outcome<Empty>

    /** The groups. */
    suspend fun groups(handle: Long): Outcome<List<GroupInfo>>

    /** One group with members and description. */
    suspend fun group(
        handle: Long,
        jid: String,
    ): Outcome<GroupInfo>

    /** Which of these user JIDs are on WhatsApp (the gateway limits how many). */
    suspend fun lookupUsers(
        handle: Long,
        jids: List<String>,
    ): Outcome<List<WaUser>>

    /** Names, about text and picture ids from the gateway's store. */
    suspend fun profiles(
        handle: Long,
        jids: List<String>,
    ): Outcome<List<WaProfile>>

    /** Like [profiles], asking WhatsApp even for fresh entries. */
    suspend fun refreshProfiles(
        handle: Long,
        jids: List<String>,
    ): Outcome<List<WaProfile>>

    /** A profile picture, unchanged, or none. */
    suspend fun picture(
        handle: Long,
        body: PictureBody,
    ): Outcome<PictureAnswer>

    /**
     * One page of the LID and number pairs the gateway learned, after the cursor [since] (null: every pair). An
     * old gateway answers `supported = false`. The pages go to `WaSyncStore.identityCatchUp`.
     */
    suspend fun identityMappings(
        handle: Long,
        since: String?,
    ): Outcome<IdentityMappingsAnswer>

    /** People sync v3: starts or joins the gateway's people job; `supported = false` on a gateway without it. */
    suspend fun peopleSyncStart(
        handle: Long,
        body: PeopleSyncStartBody,
    ): Outcome<PeopleSyncStartAnswer>

    /** People sync v3: the job's status, long-polled up to `waitMs`; `gone = true` when the gateway lost it. */
    suspend fun peopleSyncStatus(
        handle: Long,
        body: PeopleSyncStatusBody,
    ): Outcome<PeopleSyncStatusAnswer>

    /** People sync v3: one bundle part; pictures come as temp files (`picturePath`). */
    suspend fun peopleSyncBundle(
        handle: Long,
        body: PeopleSyncBundleBody,
    ): Outcome<PeopleSyncBundleAnswer>

    /** People sync v3: cancels a working job or drops a finished one. */
    suspend fun peopleSyncCancel(
        handle: Long,
        jobId: String,
    ): Outcome<Empty>

    /** The status updates (stories), mine and everyone else's. */
    suspend fun statuses(handle: Long): Outcome<StatusList>

    /** The photo or video of a status update. */
    suspend fun statusMedia(
        handle: Long,
        statusId: String,
    ): Outcome<BytesAnswer>

    /** The preview image of a status update. */
    suspend fun statusThumbnail(
        handle: Long,
        statusId: String,
    ): Outcome<BytesAnswer>

    /** Marks status updates seen. */
    suspend fun markStatusViewed(
        handle: Long,
        ids: List<String>,
    ): Outcome<Empty>

    /** Edits a message I sent (within 15 minutes). */
    suspend fun editMessage(
        handle: Long,
        req: EditMessage,
    ): Outcome<Empty>

    /** Deletes a message for everyone. */
    suspend fun revokeMessage(
        handle: Long,
        req: RevokeMessage,
    ): Outcome<Empty>

    /** Deletes a message on this account's devices. */
    suspend fun deleteForMe(
        handle: Long,
        req: DeleteForMe,
    ): Outcome<Empty>

    /** Forwards a stored message to another chat, marked forwarded (E6-WA R4; an older gateway: not found). */
    suspend fun forward(
        handle: Long,
        req: ForwardMessage,
    ): Outcome<Sent>

    /** Who got, read or played one of my messages, and when (E6-WA R4; an older gateway: not found). */
    suspend fun messageReceipts(
        handle: Long,
        req: MessageReceiptsRequest,
    ): Outcome<MessageReceipts>

    /** Stars or unstars a message. */
    suspend fun starMessage(
        handle: Long,
        req: StarMessage,
    ): Outcome<Empty>

    /** Archives, pins, mutes or marks a chat on every device. */
    suspend fun chatAction(
        handle: Long,
        req: ChatAction,
    ): Outcome<Empty>

    /** Places a WhatsApp call. */
    suspend fun placeCall(
        handle: Long,
        to: String,
    ): Outcome<CallStarted>

    /** The recent calls, newest first. */
    suspend fun calls(handle: Long): Outcome<List<CallSummary>>

    /** Answers an incoming call. */
    suspend fun acceptCall(
        handle: Long,
        callId: String,
    ): Outcome<Empty>

    /** Declines an incoming call. */
    suspend fun rejectCall(
        handle: Long,
        callId: String,
    ): Outcome<Empty>

    /** Hangs up. */
    suspend fun endCall(
        handle: Long,
        callId: String,
    ): Outcome<Empty>

    /** Mutes or unmutes the microphone of a call. */
    suspend fun setMuted(
        handle: Long,
        callId: String,
        muted: Boolean,
    ): Outcome<Empty>

    /** Opens the event stream; events arrive as `wa.event`. The answer is the stream handle. */
    suspend fun eventsStart(
        handle: Long,
        body: StartEventsBody,
    ): Outcome<HandleAnswer>

    /** Opens the audio socket of a call; the answer is the audio handle. */
    suspend fun callAudioOpen(
        handle: Long,
        callId: String,
    ): Outcome<HandleAnswer>

    /** Reconnects an event stream now instead of waiting out its backoff (a push says there is news). */
    suspend fun eventsReconnectNow(stream: Long): Outcome<Empty>

    /** Opens a gateway; the answer is its handle. */
    suspend fun open(req: WaOpenRequest): Outcome<HandleAnswer>

    /** Decodes an FCM wake-up payload. */
    suspend fun pushParse(req: PushParseRequest): Outcome<PushParseAnswer>

    /** Reads `whatsapp-link.json` of the app. */
    suspend fun linkRead(req: LinkReadRequest = LinkReadRequest()): Outcome<LinkReadAnswer>

    /** Saves the link, or removes it (`link` null). */
    suspend fun linkWrite(req: LinkWriteRequest): Outcome<Empty>

    /** Picture file names and the files to delete over the disk budget. */
    suspend fun avatarsPlan(req: AvatarsPlanRequest): Outcome<AvatarsPlanAnswer>

    /** The name to show for a JID: contact, WhatsApp name, number. */
    suspend fun names(req: WaNamesRequest): Outcome<WaNamesAnswer>

    /** Where a contact's WhatsApp actions go, and the JIDs to look up. */
    suspend fun target(req: WaTargetRequest): Outcome<WaTargetAnswer>

    /** The `@` the caret is typing (E6-WA R4). */
    suspend fun mentionQuery(req: MentionQueryRequest): Outcome<MentionQueryAnswer>

    /** The composer's `@Name`s as `@<digits>` tokens and the JIDs they mention. */
    suspend fun mentionEncode(req: MentionEncodeRequest): Outcome<MentionEncoded>

    /** The first link of a text. */
    suspend fun linkFind(req: LinkFindRequest): Outcome<LinkFindAnswer>

    /** The preview tags of the head of a page. */
    suspend fun linkParse(req: LinkParseRequest): Outcome<LinkMeta>

    /** The sections of message info: played, read, delivered, waiting. */
    suspend fun receiptSections(req: ReceiptSectionsRequest): Outcome<ReceiptSectionsAnswer>

    /** Sends a poll, a place or contact cards (E6-WA R5; an older gateway: not found). */
    suspend fun sendRich(
        handle: Long,
        req: SendRich,
    ): Outcome<Sent>

    /** My vote in a poll; an empty choice takes it back (E6-WA R5). */
    suspend fun pollVote(
        handle: Long,
        req: PollVote,
    ): Outcome<Empty>

    /** Stops presence updates for a contact: its chat left the screen (E6-WA R5). */
    suspend fun unsubscribePresence(
        handle: Long,
        jid: String,
    ): Outcome<Empty>

    /** Whether a poll draft can be sent, and how it goes (trimmed). */
    suspend fun pollCheck(req: PollCheckRequest): Outcome<PollCheckAnswer>

    /** What a poll bubble draws: counts, shares, mine, the leader. */
    suspend fun pollView(req: PollViewRequest): Outcome<PollView>

    /** The cards of a vCard text. */
    suspend fun vcardParse(req: VcardParseRequest): Outcome<VcardParseAnswer>

    /** The vCard Rosty sends for one contact. */
    suspend fun vcardBuild(req: VcardBuildRequest): Outcome<VcardBuildAnswer>

    /** A place's title, subtitle, coordinates and `geo:` link. */
    suspend fun placeView(req: PlaceViewRequest): Outcome<PlaceView>

    /** The tiles of a small map of a point. */
    suspend fun staticMap(req: StaticMapRequest): Outcome<StaticMap>

    /** The header's presence line: typing, recording, online, last seen or nothing. */
    suspend fun presenceView(req: PresenceViewRequest): Outcome<HeaderPresence>

    /** Changes a group (E6-WA R6); a refusal of WhatsApp is a conflict, an older gateway not found. */
    suspend fun groupAction(
        handle: Long,
        req: dev.rosty.core.model.wa.GroupAction,
    ): Outcome<dev.rosty.core.model.wa.GroupActionDone> = unsupported("wa.group_action")

    /** Creates a group (E6-WA R6). */
    suspend fun groupCreate(
        handle: Long,
        req: dev.rosty.core.model.wa.CreateGroup,
    ): Outcome<dev.rosty.core.model.wa.GroupCreated> = unsupported("wa.group_create")

    /** The group an invite link leads to (E6-WA R6); not found for a reset or unknown code. */
    suspend fun groupInvitePreview(
        handle: Long,
        code: String,
    ): Outcome<dev.rosty.core.model.wa.InvitePreview> = unsupported("wa.group_invite_preview")

    /** Joins a group with an invite link (E6-WA R6). */
    suspend fun groupJoin(
        handle: Long,
        code: String,
    ): Outcome<dev.rosty.core.model.wa.GroupJoined> = unsupported("wa.group_join")

    /** The pending join requests of a group (E6-WA R6). */
    suspend fun groupRequests(
        handle: Long,
        jid: String,
    ): Outcome<dev.rosty.core.model.wa.JoinRequestsAnswer> = unsupported("wa.group_requests")

    /** A community's groups (E6-WA R6). */
    suspend fun groupSubgroups(
        handle: Long,
        jid: String,
    ): Outcome<dev.rosty.core.model.wa.SubgroupsAnswer> = unsupported("wa.group_subgroups")

    /** The notice line of a group change (E6-WA R6). */
    suspend fun groupNotice(
        req: dev.rosty.core.model.wa.GroupNoticeRequest,
    ): Outcome<dev.rosty.core.model.wa.GroupNotice> = unsupported("wa.group_notice")

    /** An invite link in a text (E6-WA R6). */
    suspend fun inviteFind(
        req: dev.rosty.core.model.wa.InviteFindRequest,
    ): Outcome<dev.rosty.core.model.wa.InviteFindAnswer> = unsupported("wa.invite_find")

    /** The summary of a bulk action's results (E6-WA R6). */
    suspend fun groupResults(
        req: dev.rosty.core.model.wa.GroupResultsRequest,
    ): Outcome<dev.rosty.core.model.wa.BulkSummary> = unsupported("wa.group_results")

    /** Whether one role may act on another (E6-WA R6). */
    suspend fun groupCan(
        req: dev.rosty.core.model.wa.GroupCanRequest,
    ): Outcome<dev.rosty.core.model.wa.GroupCanAnswer> = unsupported("wa.group_can")

    /** Posts an update of mine to its audience (E6-WA R7). */
    suspend fun statusPost(
        handle: Long,
        req: dev.rosty.core.model.wa.PostStatus,
    ): Outcome<dev.rosty.core.model.wa.StatusPosted> = unsupported("wa.status_post")

    /** Who viewed an update of mine (E6-WA R7). */
    suspend fun statusViewers(
        handle: Long,
        id: String,
    ): Outcome<dev.rosty.core.model.wa.StatusViewersAnswer> = unsupported("wa.status_viewers")

    /** Deletes an update of mine for everyone (E6-WA R7). */
    suspend fun statusRevoke(
        handle: Long,
        id: String,
    ): Outcome<Empty> = unsupported("wa.status_revoke")

    /** Replies to an update in its author's chat (E6-WA R7). */
    suspend fun statusReply(
        handle: Long,
        req: dev.rosty.core.model.wa.StatusReply,
    ): Outcome<dev.rosty.core.model.wa.Sent> = unsupported("wa.status_reply")

    /** The blocklist as WhatsApp lists it now (E6-WA R7). */
    suspend fun blocklist(handle: Long): Outcome<dev.rosty.core.model.wa.BlocklistAnswer> = unsupported("wa.blocklist")

    /** Blocks or unblocks a person; a conflict when WhatsApp refuses (E6-WA R7). */
    suspend fun block(
        handle: Long,
        req: dev.rosty.core.model.wa.SetBlocked,
    ): Outcome<Empty> = unsupported("wa.block")

    /** My privacy settings in WhatsApp's words (E6-WA R7). */
    suspend fun privacy(handle: Long): Outcome<dev.rosty.core.model.wa.PrivacySettings> = unsupported("wa.privacy")

    /** Changes one privacy setting (E6-WA R7). */
    suspend fun privacySet(
        handle: Long,
        req: dev.rosty.core.model.wa.PrivacyEntry,
    ): Outcome<Empty> = unsupported("wa.privacy_set")

    /** Changes my name, about or picture (E6-WA R7). */
    suspend fun profileSet(
        handle: Long,
        req: dev.rosty.core.model.wa.ProfileChange,
    ): Outcome<Empty> = unsupported("wa.profile_set")

    /** Has the sender's phone upload expired media again (E6-WA R7). */
    suspend fun mediaReupload(
        handle: Long,
        chat: String,
        messageId: String,
    ): Outcome<dev.rosty.core.model.wa.MediaReuploaded> = unsupported("wa.media_reupload")

    /** Asks my phone for older messages of a chat (E6-WA R7). */
    suspend fun historyAsk(
        handle: Long,
        jid: String,
        count: Int,
    ): Outcome<dev.rosty.core.model.wa.HistoryAsked> = unsupported("wa.history_ask")

    /** Searches the gateway's store (E6-WA R7). */
    suspend fun searchGateway(
        handle: Long,
        req: dev.rosty.core.model.wa.GatewaySearchBody,
    ): Outcome<dev.rosty.core.model.wa.GatewayHits> = unsupported("wa.search_gateway")

    /** The privacy page from what WhatsApp reported (E6-WA R7). */
    suspend fun privacyPage(
        req: dev.rosty.core.model.wa.PrivacyPageRequest,
    ): Outcome<dev.rosty.core.model.wa.PrivacyPage> = unsupported("wa.privacy_page")

    /** Which updates the feed shows: live, not by someone I blocked (E6-WA R7). */
    suspend fun statusVisible(
        req: dev.rosty.core.model.wa.StatusVisibleRequest,
    ): Outcome<dev.rosty.core.model.wa.StatusVisibleAnswer> = unsupported("wa.status_visible")

    /** One step of the older-history cursor (E6-WA R7). */
    suspend fun historyStep(
        req: dev.rosty.core.model.wa.HistoryStepRequest,
    ): Outcome<dev.rosty.core.model.wa.HistoryStepAnswer> = unsupported("wa.history_step")

    /** One step of the expired-media machine (E6-WA R7). */
    suspend fun mediaRetryStep(
        req: dev.rosty.core.model.wa.MediaRetryStepRequest,
    ): Outcome<dev.rosty.core.model.wa.MediaRetryStepAnswer> = unsupported("wa.media_retry_step")

    /** The status audience cleaned, or why it cannot be posted to (E6-WA R7). */
    suspend fun audienceCheck(
        req: dev.rosty.core.model.wa.AudienceCheckRequest,
    ): Outcome<dev.rosty.core.model.wa.AudienceCheckAnswer> = unsupported("wa.audience_check")

    companion object {
        /** The Rust op behind each method. */
        val ops: List<String> =
            listOf(
                "wa.create_instance",
                "wa.status",
                "wa.relink",
                "wa.delete_instance",
                "wa.mint_key",
                "wa.keys",
                "wa.revoke_key",
                "wa.register_push",
                "wa.chats",
                "wa.chats_with_meta",
                "wa.messages",
                "wa.messages_with_meta",
                "wa.send_text",
                "wa.schedule_text",
                "wa.scheduled",
                "wa.cancel_scheduled",
                "wa.send_media",
                "wa.send_media_with",
                "wa.media",
                "wa.thumbnail",
                "wa.react",
                "wa.mark_read",
                "wa.mark_played",
                "wa.set_presence",
                "wa.subscribe_presence",
                "wa.chat_state",
                "wa.groups",
                "wa.group",
                "wa.lookup_users",
                "wa.profiles",
                "wa.refresh_profiles",
                "wa.picture",
                "wa.identity_mappings",
                "wa.people_sync_start",
                "wa.people_sync_status",
                "wa.people_sync_bundle",
                "wa.people_sync_cancel",
                "wa.statuses",
                "wa.status_media",
                "wa.status_thumbnail",
                "wa.mark_status_viewed",
                "wa.edit_message",
                "wa.revoke_message",
                "wa.delete_for_me",
                "wa.forward",
                "wa.message_receipts",
                "wa.star_message",
                "wa.chat_action",
                "wa.place_call",
                "wa.calls",
                "wa.accept_call",
                "wa.reject_call",
                "wa.end_call",
                "wa.set_muted",
                "wa.events_start",
                "wa.call_audio_open",
                "wa.events_reconnect_now",
                "wa.open",
                "wa.push_parse",
                "wa.link_read",
                "wa.link_write",
                "wa.avatars_plan",
                "wa.names",
                "wa.target",
                "wa.mention_query",
                "wa.mention_encode",
                "wa.link_find",
                "wa.link_parse",
                "wa.receipt_sections",
                "wa.send_rich",
                "wa.poll_vote",
                "wa.unsubscribe_presence",
                "wa.poll_check",
                "wa.poll_view",
                "wa.vcard_parse",
                "wa.vcard_build",
                "wa.place_view",
                "wa.static_map",
                "wa.presence_view",
                "wa.group_action",
                "wa.group_create",
                "wa.group_invite_preview",
                "wa.group_join",
                "wa.group_requests",
                "wa.group_subgroups",
                "wa.group_notice",
                "wa.invite_find",
                "wa.group_results",
                "wa.group_can",
                "wa.status_post",
                "wa.status_viewers",
                "wa.status_revoke",
                "wa.status_reply",
                "wa.blocklist",
                "wa.block",
                "wa.privacy",
                "wa.privacy_set",
                "wa.profile_set",
                "wa.media_reupload",
                "wa.history_ask",
                "wa.search_gateway",
                "wa.privacy_page",
                "wa.status_visible",
                "wa.history_step",
                "wa.media_retry_step",
                "wa.audience_check",
            )
    }
}

private fun <T> unsupported(op: String): Outcome<T> =
    Outcome.Err(
        dev.rosty.core.RustError
            .Unsupported(op),
    )

/** [WaOps] over a [RustCore]; the real core runs every call on `RustDispatcher`. */
class NativeWaOps(
    private val core: RustCore = NativeRustCore(),
) : WaOps {
    private suspend fun <B, A> gateway(
        op: String,
        handle: Long,
        body: B,
        bodySer: KSerializer<B>,
        ans: KSerializer<A>,
    ) = core.call(op, WithHandle(handle, body), WithHandleSerializer(bodySer), ans)

    override suspend fun createInstance(
        handle: Long,
        req: CreateInstance,
    ) = gateway("wa.create_instance", handle, req, CreateInstance.serializer(), CreatedInstance.serializer())

    override suspend fun status(handle: Long) =
        gateway("wa.status", handle, Empty, Empty.serializer(), InstanceStatus.serializer())

    override suspend fun relink(
        handle: Long,
        link: LinkRequest,
    ) = gateway("wa.relink", handle, link, LinkRequest.serializer(), Empty.serializer())

    override suspend fun deleteInstance(handle: Long) =
        gateway("wa.delete_instance", handle, Empty, Empty.serializer(), Empty.serializer())

    override suspend fun mintKey(
        handle: Long,
        label: String,
    ) = gateway("wa.mint_key", handle, LabelBody(label), LabelBody.serializer(), IssuedKey.serializer())

    override suspend fun keys(handle: Long) =
        gateway("wa.keys", handle, Empty, Empty.serializer(), ListSerializer(KeyInfo.serializer()))

    override suspend fun revokeKey(
        handle: Long,
        keyId: String,
    ) = gateway("wa.revoke_key", handle, KeyIdBody(keyId), KeyIdBody.serializer(), Empty.serializer())

    override suspend fun registerPush(
        handle: Long,
        req: PushRegistration,
    ) = gateway("wa.register_push", handle, req, PushRegistration.serializer(), Empty.serializer())

    override suspend fun chats(handle: Long) =
        gateway("wa.chats", handle, Empty, Empty.serializer(), ListSerializer(ChatSummary.serializer()))

    override suspend fun chatsWithMeta(handle: Long) =
        gateway("wa.chats_with_meta", handle, Empty, Empty.serializer(), ListSerializer(RichChat.serializer()))

    override suspend fun messages(
        handle: Long,
        chat: String,
        beforeMs: Long?,
        limit: Int?,
    ) = gateway(
        "wa.messages",
        handle,
        MessagesBody(chat, beforeMs, limit),
        MessagesBody.serializer(),
        ListSerializer(WaMessage.serializer()),
    )

    override suspend fun messagesWithMeta(
        handle: Long,
        chat: String,
        beforeMs: Long?,
        limit: Int?,
    ) = gateway(
        "wa.messages_with_meta",
        handle,
        MessagesBody(chat, beforeMs, limit),
        MessagesBody.serializer(),
        ListSerializer(RichMessage.serializer()),
    )

    override suspend fun sendText(
        handle: Long,
        req: SendText,
    ) = gateway("wa.send_text", handle, req, SendText.serializer(), Sent.serializer())

    override suspend fun scheduleText(
        handle: Long,
        req: ScheduleText,
    ) = gateway("wa.schedule_text", handle, req, ScheduleText.serializer(), ScheduledText.serializer())

    override suspend fun scheduled(handle: Long) =
        gateway("wa.scheduled", handle, Empty, Empty.serializer(), ListSerializer(ScheduledText.serializer()))

    override suspend fun cancelScheduled(
        handle: Long,
        scheduledId: String,
    ) = gateway("wa.cancel_scheduled", handle, IdBody(scheduledId), IdBody.serializer(), Empty.serializer())

    override suspend fun sendMedia(
        handle: Long,
        body: SendMediaBody,
    ) = gateway("wa.send_media", handle, body, SendMediaBody.serializer(), Sent.serializer())

    override suspend fun sendMediaWith(
        handle: Long,
        body: SendMediaWithBody,
    ) = gateway("wa.send_media_with", handle, body, SendMediaWithBody.serializer(), Sent.serializer())

    override suspend fun media(
        handle: Long,
        messageId: String,
    ) = gateway("wa.media", handle, MessageIdBody(messageId), MessageIdBody.serializer(), BytesAnswer.serializer())

    override suspend fun thumbnail(
        handle: Long,
        messageId: String,
    ) = gateway("wa.thumbnail", handle, MessageIdBody(messageId), MessageIdBody.serializer(), BytesAnswer.serializer())

    override suspend fun react(
        handle: Long,
        req: SendReaction,
    ) = gateway("wa.react", handle, req, SendReaction.serializer(), Empty.serializer())

    override suspend fun markRead(
        handle: Long,
        req: MarkRead,
    ) = gateway("wa.mark_read", handle, req, MarkRead.serializer(), Empty.serializer())

    override suspend fun markPlayed(
        handle: Long,
        req: MarkRead,
    ) = gateway("wa.mark_played", handle, req, MarkRead.serializer(), Empty.serializer())

    override suspend fun setPresence(
        handle: Long,
        available: Boolean,
    ) = gateway("wa.set_presence", handle, PresenceBody(available), PresenceBody.serializer(), Empty.serializer())

    override suspend fun subscribePresence(
        handle: Long,
        jid: String,
    ) = gateway("wa.subscribe_presence", handle, JidBody(jid), JidBody.serializer(), Empty.serializer())

    override suspend fun chatState(
        handle: Long,
        req: ChatState,
    ) = gateway("wa.chat_state", handle, req, ChatState.serializer(), Empty.serializer())

    override suspend fun groups(handle: Long) =
        gateway("wa.groups", handle, Empty, Empty.serializer(), ListSerializer(GroupInfo.serializer()))

    override suspend fun group(
        handle: Long,
        jid: String,
    ) = gateway("wa.group", handle, JidBody(jid), JidBody.serializer(), GroupInfo.serializer())

    override suspend fun lookupUsers(
        handle: Long,
        jids: List<String>,
    ) = gateway("wa.lookup_users", handle, JidsBody(jids), JidsBody.serializer(), ListSerializer(WaUser.serializer()))

    override suspend fun profiles(
        handle: Long,
        jids: List<String>,
    ) = gateway("wa.profiles", handle, JidsBody(jids), JidsBody.serializer(), ListSerializer(WaProfile.serializer()))

    override suspend fun refreshProfiles(
        handle: Long,
        jids: List<String>,
    ) = gateway(
        "wa.refresh_profiles",
        handle,
        JidsBody(jids),
        JidsBody.serializer(),
        ListSerializer(WaProfile.serializer()),
    )

    override suspend fun picture(
        handle: Long,
        body: PictureBody,
    ) = gateway("wa.picture", handle, body, PictureBody.serializer(), PictureAnswer.serializer())

    override suspend fun identityMappings(
        handle: Long,
        since: String?,
    ) = gateway(
        "wa.identity_mappings",
        handle,
        IdentityMappingsBody(since),
        IdentityMappingsBody.serializer(),
        IdentityMappingsAnswer.serializer(),
    )

    override suspend fun peopleSyncStart(
        handle: Long,
        body: PeopleSyncStartBody,
    ) = gateway(
        "wa.people_sync_start",
        handle,
        body,
        PeopleSyncStartBody.serializer(),
        PeopleSyncStartAnswer.serializer(),
    )

    override suspend fun peopleSyncStatus(
        handle: Long,
        body: PeopleSyncStatusBody,
    ) = gateway(
        "wa.people_sync_status",
        handle,
        body,
        PeopleSyncStatusBody.serializer(),
        PeopleSyncStatusAnswer.serializer(),
    )

    override suspend fun peopleSyncBundle(
        handle: Long,
        body: PeopleSyncBundleBody,
    ) = gateway(
        "wa.people_sync_bundle",
        handle,
        body,
        PeopleSyncBundleBody.serializer(),
        PeopleSyncBundleAnswer.serializer(),
    )

    override suspend fun peopleSyncCancel(
        handle: Long,
        jobId: String,
    ) = gateway(
        "wa.people_sync_cancel",
        handle,
        PeopleSyncJobBody(jobId),
        PeopleSyncJobBody.serializer(),
        Empty.serializer(),
    )

    override suspend fun statuses(handle: Long) =
        gateway("wa.statuses", handle, Empty, Empty.serializer(), StatusList.serializer())

    override suspend fun statusMedia(
        handle: Long,
        statusId: String,
    ) = gateway("wa.status_media", handle, IdBody(statusId), IdBody.serializer(), BytesAnswer.serializer())

    override suspend fun statusThumbnail(
        handle: Long,
        statusId: String,
    ) = gateway("wa.status_thumbnail", handle, IdBody(statusId), IdBody.serializer(), BytesAnswer.serializer())

    override suspend fun markStatusViewed(
        handle: Long,
        ids: List<String>,
    ) = gateway("wa.mark_status_viewed", handle, IdsBody(ids), IdsBody.serializer(), Empty.serializer())

    override suspend fun editMessage(
        handle: Long,
        req: EditMessage,
    ) = gateway("wa.edit_message", handle, req, EditMessage.serializer(), Empty.serializer())

    override suspend fun revokeMessage(
        handle: Long,
        req: RevokeMessage,
    ) = gateway("wa.revoke_message", handle, req, RevokeMessage.serializer(), Empty.serializer())

    override suspend fun deleteForMe(
        handle: Long,
        req: DeleteForMe,
    ) = gateway("wa.delete_for_me", handle, req, DeleteForMe.serializer(), Empty.serializer())

    override suspend fun forward(
        handle: Long,
        req: ForwardMessage,
    ) = gateway("wa.forward", handle, req, ForwardMessage.serializer(), Sent.serializer())

    override suspend fun messageReceipts(
        handle: Long,
        req: MessageReceiptsRequest,
    ) = gateway(
        "wa.message_receipts",
        handle,
        req,
        MessageReceiptsRequest.serializer(),
        MessageReceipts.serializer(),
    )

    override suspend fun starMessage(
        handle: Long,
        req: StarMessage,
    ) = gateway("wa.star_message", handle, req, StarMessage.serializer(), Empty.serializer())

    override suspend fun chatAction(
        handle: Long,
        req: ChatAction,
    ) = gateway("wa.chat_action", handle, req, ChatAction.serializer(), Empty.serializer())

    override suspend fun placeCall(
        handle: Long,
        to: String,
    ) = gateway("wa.place_call", handle, PlaceCallBody(to), PlaceCallBody.serializer(), CallStarted.serializer())

    override suspend fun calls(handle: Long) =
        gateway("wa.calls", handle, Empty, Empty.serializer(), ListSerializer(CallSummary.serializer()))

    override suspend fun acceptCall(
        handle: Long,
        callId: String,
    ) = gateway("wa.accept_call", handle, CallIdBody(callId), CallIdBody.serializer(), Empty.serializer())

    override suspend fun rejectCall(
        handle: Long,
        callId: String,
    ) = gateway("wa.reject_call", handle, CallIdBody(callId), CallIdBody.serializer(), Empty.serializer())

    override suspend fun endCall(
        handle: Long,
        callId: String,
    ) = gateway("wa.end_call", handle, CallIdBody(callId), CallIdBody.serializer(), Empty.serializer())

    override suspend fun setMuted(
        handle: Long,
        callId: String,
        muted: Boolean,
    ) = gateway("wa.set_muted", handle, CallMuteBody(callId, muted), CallMuteBody.serializer(), Empty.serializer())

    override suspend fun eventsStart(
        handle: Long,
        body: StartEventsBody,
    ) = gateway("wa.events_start", handle, body, StartEventsBody.serializer(), HandleAnswer.serializer())

    override suspend fun callAudioOpen(
        handle: Long,
        callId: String,
    ) = gateway("wa.call_audio_open", handle, CallIdBody(callId), CallIdBody.serializer(), HandleAnswer.serializer())

    override suspend fun eventsReconnectNow(stream: Long) =
        gateway("wa.events_reconnect_now", stream, Empty, Empty.serializer(), Empty.serializer())

    override suspend fun open(req: WaOpenRequest) =
        core.call("wa.open", req, WaOpenRequest.serializer(), HandleAnswer.serializer())

    override suspend fun pushParse(req: PushParseRequest) =
        core.call("wa.push_parse", req, PushParseRequest.serializer(), PushParseAnswer.serializer())

    override suspend fun linkRead(req: LinkReadRequest) =
        core.call("wa.link_read", req, LinkReadRequest.serializer(), LinkReadAnswer.serializer())

    override suspend fun linkWrite(req: LinkWriteRequest) =
        core.call("wa.link_write", req, LinkWriteRequest.serializer(), Empty.serializer())

    override suspend fun avatarsPlan(req: AvatarsPlanRequest) =
        core.call("wa.avatars_plan", req, AvatarsPlanRequest.serializer(), AvatarsPlanAnswer.serializer())

    override suspend fun names(req: WaNamesRequest) =
        core.call("wa.names", req, WaNamesRequest.serializer(), WaNamesAnswer.serializer())

    override suspend fun target(req: WaTargetRequest) =
        core.call("wa.target", req, WaTargetRequest.serializer(), WaTargetAnswer.serializer())

    override suspend fun mentionQuery(req: MentionQueryRequest) =
        core.call("wa.mention_query", req, MentionQueryRequest.serializer(), MentionQueryAnswer.serializer())

    override suspend fun mentionEncode(req: MentionEncodeRequest) =
        core.call("wa.mention_encode", req, MentionEncodeRequest.serializer(), MentionEncoded.serializer())

    override suspend fun linkFind(req: LinkFindRequest) =
        core.call("wa.link_find", req, LinkFindRequest.serializer(), LinkFindAnswer.serializer())

    override suspend fun linkParse(req: LinkParseRequest) =
        core.call("wa.link_parse", req, LinkParseRequest.serializer(), LinkMeta.serializer())

    override suspend fun receiptSections(req: ReceiptSectionsRequest) =
        core.call(
            "wa.receipt_sections",
            req,
            ReceiptSectionsRequest.serializer(),
            ReceiptSectionsAnswer.serializer(),
        )

    override suspend fun sendRich(
        handle: Long,
        req: SendRich,
    ) = gateway("wa.send_rich", handle, req, SendRich.serializer(), Sent.serializer())

    override suspend fun pollVote(
        handle: Long,
        req: PollVote,
    ) = gateway("wa.poll_vote", handle, req, PollVote.serializer(), Empty.serializer())

    override suspend fun unsubscribePresence(
        handle: Long,
        jid: String,
    ) = gateway("wa.unsubscribe_presence", handle, JidBody(jid), JidBody.serializer(), Empty.serializer())

    override suspend fun pollCheck(req: PollCheckRequest) =
        core.call("wa.poll_check", req, PollCheckRequest.serializer(), PollCheckAnswer.serializer())

    override suspend fun pollView(req: PollViewRequest) =
        core.call("wa.poll_view", req, PollViewRequest.serializer(), PollView.serializer())

    override suspend fun vcardParse(req: VcardParseRequest) =
        core.call("wa.vcard_parse", req, VcardParseRequest.serializer(), VcardParseAnswer.serializer())

    override suspend fun vcardBuild(req: VcardBuildRequest) =
        core.call("wa.vcard_build", req, VcardBuildRequest.serializer(), VcardBuildAnswer.serializer())

    override suspend fun placeView(req: PlaceViewRequest) =
        core.call("wa.place_view", req, PlaceViewRequest.serializer(), PlaceView.serializer())

    override suspend fun staticMap(req: StaticMapRequest) =
        core.call("wa.static_map", req, StaticMapRequest.serializer(), StaticMap.serializer())

    override suspend fun presenceView(req: PresenceViewRequest) =
        core.call("wa.presence_view", req, PresenceViewRequest.serializer(), HeaderPresence.serializer())

    override suspend fun groupAction(
        handle: Long,
        req: dev.rosty.core.model.wa.GroupAction,
    ) = gateway(
        "wa.group_action",
        handle,
        req,
        dev.rosty.core.model.wa.GroupAction
            .serializer(),
        dev.rosty.core.model.wa.GroupActionDone
            .serializer(),
    )

    override suspend fun groupCreate(
        handle: Long,
        req: dev.rosty.core.model.wa.CreateGroup,
    ) = gateway(
        "wa.group_create",
        handle,
        req,
        dev.rosty.core.model.wa.CreateGroup
            .serializer(),
        dev.rosty.core.model.wa.GroupCreated
            .serializer(),
    )

    override suspend fun groupInvitePreview(
        handle: Long,
        code: String,
    ) = gateway(
        "wa.group_invite_preview",
        handle,
        dev.rosty.core.model.wa
            .InviteCodeBody(code),
        dev.rosty.core.model.wa.InviteCodeBody
            .serializer(),
        dev.rosty.core.model.wa.InvitePreview
            .serializer(),
    )

    override suspend fun groupJoin(
        handle: Long,
        code: String,
    ) = gateway(
        "wa.group_join",
        handle,
        dev.rosty.core.model.wa
            .InviteCodeBody(code),
        dev.rosty.core.model.wa.InviteCodeBody
            .serializer(),
        dev.rosty.core.model.wa.GroupJoined
            .serializer(),
    )

    override suspend fun groupRequests(
        handle: Long,
        jid: String,
    ) = gateway(
        "wa.group_requests",
        handle,
        JidBody(jid),
        JidBody.serializer(),
        dev.rosty.core.model.wa.JoinRequestsAnswer
            .serializer(),
    )

    override suspend fun groupSubgroups(
        handle: Long,
        jid: String,
    ) = gateway(
        "wa.group_subgroups",
        handle,
        JidBody(jid),
        JidBody.serializer(),
        dev.rosty.core.model.wa.SubgroupsAnswer
            .serializer(),
    )

    override suspend fun groupNotice(req: dev.rosty.core.model.wa.GroupNoticeRequest) =
        core.call(
            "wa.group_notice",
            req,
            dev.rosty.core.model.wa.GroupNoticeRequest
                .serializer(),
            dev.rosty.core.model.wa.GroupNotice
                .serializer(),
        )

    override suspend fun inviteFind(req: dev.rosty.core.model.wa.InviteFindRequest) =
        core.call(
            "wa.invite_find",
            req,
            dev.rosty.core.model.wa.InviteFindRequest
                .serializer(),
            dev.rosty.core.model.wa.InviteFindAnswer
                .serializer(),
        )

    override suspend fun groupResults(req: dev.rosty.core.model.wa.GroupResultsRequest) =
        core.call(
            "wa.group_results",
            req,
            dev.rosty.core.model.wa.GroupResultsRequest
                .serializer(),
            dev.rosty.core.model.wa.BulkSummary
                .serializer(),
        )

    override suspend fun groupCan(req: dev.rosty.core.model.wa.GroupCanRequest) =
        core.call(
            "wa.group_can",
            req,
            dev.rosty.core.model.wa.GroupCanRequest
                .serializer(),
            dev.rosty.core.model.wa.GroupCanAnswer
                .serializer(),
        )

    override suspend fun statusPost(
        handle: Long,
        req: dev.rosty.core.model.wa.PostStatus,
    ) = gateway(
        "wa.status_post",
        handle,
        req,
        dev.rosty.core.model.wa.PostStatus
            .serializer(),
        dev.rosty.core.model.wa.StatusPosted
            .serializer(),
    )

    override suspend fun statusViewers(
        handle: Long,
        id: String,
    ) = gateway(
        "wa.status_viewers",
        handle,
        dev.rosty.core.model.wa
            .IdBody(id),
        dev.rosty.core.model.wa.IdBody
            .serializer(),
        dev.rosty.core.model.wa.StatusViewersAnswer
            .serializer(),
    )

    override suspend fun statusRevoke(
        handle: Long,
        id: String,
    ) = gateway(
        "wa.status_revoke",
        handle,
        dev.rosty.core.model.wa
            .IdBody(id),
        dev.rosty.core.model.wa.IdBody
            .serializer(),
        Empty.serializer(),
    )

    override suspend fun statusReply(
        handle: Long,
        req: dev.rosty.core.model.wa.StatusReply,
    ) = gateway(
        "wa.status_reply",
        handle,
        req,
        dev.rosty.core.model.wa.StatusReply
            .serializer(),
        dev.rosty.core.model.wa.Sent
            .serializer(),
    )

    override suspend fun blocklist(handle: Long) =
        gateway(
            "wa.blocklist",
            handle,
            Empty,
            Empty.serializer(),
            dev.rosty.core.model.wa.BlocklistAnswer
                .serializer(),
        )

    override suspend fun block(
        handle: Long,
        req: dev.rosty.core.model.wa.SetBlocked,
    ) = gateway(
        "wa.block",
        handle,
        req,
        dev.rosty.core.model.wa.SetBlocked
            .serializer(),
        Empty.serializer(),
    )

    override suspend fun privacy(handle: Long) =
        gateway(
            "wa.privacy",
            handle,
            Empty,
            Empty.serializer(),
            dev.rosty.core.model.wa.PrivacySettings
                .serializer(),
        )

    override suspend fun privacySet(
        handle: Long,
        req: dev.rosty.core.model.wa.PrivacyEntry,
    ) = gateway(
        "wa.privacy_set",
        handle,
        req,
        dev.rosty.core.model.wa.PrivacyEntry
            .serializer(),
        Empty.serializer(),
    )

    override suspend fun profileSet(
        handle: Long,
        req: dev.rosty.core.model.wa.ProfileChange,
    ) = gateway(
        "wa.profile_set",
        handle,
        req,
        dev.rosty.core.model.wa.ProfileChange
            .serializer(),
        Empty.serializer(),
    )

    override suspend fun mediaReupload(
        handle: Long,
        chat: String,
        messageId: String,
    ) = gateway(
        "wa.media_reupload",
        handle,
        dev.rosty.core.model.wa
            .ReuploadBody(chat, messageId),
        dev.rosty.core.model.wa.ReuploadBody
            .serializer(),
        dev.rosty.core.model.wa.MediaReuploaded
            .serializer(),
    )

    override suspend fun historyAsk(
        handle: Long,
        jid: String,
        count: Int,
    ) = gateway(
        "wa.history_ask",
        handle,
        dev.rosty.core.model.wa
            .HistoryAskBody(jid, count),
        dev.rosty.core.model.wa.HistoryAskBody
            .serializer(),
        dev.rosty.core.model.wa.HistoryAsked
            .serializer(),
    )

    override suspend fun searchGateway(
        handle: Long,
        req: dev.rosty.core.model.wa.GatewaySearchBody,
    ) = gateway(
        "wa.search_gateway",
        handle,
        req,
        dev.rosty.core.model.wa.GatewaySearchBody
            .serializer(),
        dev.rosty.core.model.wa.GatewayHits
            .serializer(),
    )

    override suspend fun privacyPage(req: dev.rosty.core.model.wa.PrivacyPageRequest) =
        core.call(
            "wa.privacy_page",
            req,
            dev.rosty.core.model.wa.PrivacyPageRequest
                .serializer(),
            dev.rosty.core.model.wa.PrivacyPage
                .serializer(),
        )

    override suspend fun statusVisible(req: dev.rosty.core.model.wa.StatusVisibleRequest) =
        core.call(
            "wa.status_visible",
            req,
            dev.rosty.core.model.wa.StatusVisibleRequest
                .serializer(),
            dev.rosty.core.model.wa.StatusVisibleAnswer
                .serializer(),
        )

    override suspend fun historyStep(req: dev.rosty.core.model.wa.HistoryStepRequest) =
        core.call(
            "wa.history_step",
            req,
            dev.rosty.core.model.wa.HistoryStepRequest
                .serializer(),
            dev.rosty.core.model.wa.HistoryStepAnswer
                .serializer(),
        )

    override suspend fun mediaRetryStep(req: dev.rosty.core.model.wa.MediaRetryStepRequest) =
        core.call(
            "wa.media_retry_step",
            req,
            dev.rosty.core.model.wa.MediaRetryStepRequest
                .serializer(),
            dev.rosty.core.model.wa.MediaRetryStepAnswer
                .serializer(),
        )

    override suspend fun audienceCheck(req: dev.rosty.core.model.wa.AudienceCheckRequest) =
        core.call(
            "wa.audience_check",
            req,
            dev.rosty.core.model.wa.AudienceCheckRequest
                .serializer(),
            dev.rosty.core.model.wa.AudienceCheckAnswer
                .serializer(),
        )
}

/**
 * `wa.settings_apply` (R9-3): the WhatsApp settings state machine, pure and stateless. The caller keeps the
 * answer's `model` and sends it back with the next input; the `view` is what the page draws and the `effects` are
 * what the screen must run (gateway calls, save, clipboard). Failures: `Invalid` for a model or input that does not
 * decode.
 */
interface WaSettingsOps {
    suspend fun apply(req: SettingsApplyRequest): Outcome<SettingsApplyAnswer>

    companion object {
        val ops: List<String> = listOf("wa.settings_apply")
    }
}

class NativeWaSettingsOps(
    private val core: RustCore = NativeRustCore(),
) : WaSettingsOps {
    override suspend fun apply(req: SettingsApplyRequest) =
        core.call(
            "wa.settings_apply",
            req,
            SettingsApplyRequest.serializer(),
            SettingsApplyAnswer.serializer(),
        )
}
