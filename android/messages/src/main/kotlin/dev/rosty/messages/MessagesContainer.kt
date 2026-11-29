package dev.rosty.messages

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import dev.rosty.core.Outcome
import dev.rosty.core.Rust
import dev.rosty.core.model.wa.MessageMeta
import dev.rosty.core.model.wa.WaIds
import dev.rosty.core.model.wa.WaSyncAction
import dev.rosty.core.ops.ChatOps
import dev.rosty.core.ops.MessagesOps
import dev.rosty.core.ops.NativeChatOps
import dev.rosty.core.ops.NativeMessagesOps
import dev.rosty.core.ops.NativeQrOps
import dev.rosty.core.ops.NativeSearchOps
import dev.rosty.core.ops.NativeSharedOps
import dev.rosty.core.ops.QrOps
import dev.rosty.core.ops.SearchOps
import dev.rosty.core.ops.SharedOps
import dev.rosty.design.time.SystemRostyClock
import dev.rosty.messages.data.ContactBook
import dev.rosty.messages.data.MessagesStore
import dev.rosty.messages.inbox.ResourceInboxWords
import dev.rosty.messages.inbox.waPreview
import dev.rosty.messages.names.LiveNames
import dev.rosty.messages.names.PacedAsks
import dev.rosty.messages.names.PersonNames
import dev.rosty.messages.names.StoredWaNames
import dev.rosty.messages.notify.AnnouncerSources
import dev.rosty.messages.notify.LockedWhatsAppNotice
import dev.rosty.messages.notify.MessageAnnouncer
import dev.rosty.messages.notify.MessagesNotifier
import dev.rosty.messages.notify.NotifyPolicy
import dev.rosty.messages.notify.ReplyRouter
import dev.rosty.messages.remind.RemindCenter
import dev.rosty.messages.schedule.FileQueueStore
import dev.rosty.messages.schedule.GatewayWaScheduleRemote
import dev.rosty.messages.schedule.ScheduleCenter
import dev.rosty.messages.spam.CodeCleanup
import dev.rosty.messages.spam.CodeCleanupWorker
import dev.rosty.messages.spam.SpamActions
import dev.rosty.messages.starred.StarCenter
import dev.rosty.messages.starred.realStarCenter
import dev.rosty.messages.wa.GatewayWaRemote
import dev.rosty.messages.wa.MemoryWaDrafts
import dev.rosty.messages.wa.StoreWaChats
import dev.rosty.messages.wa.UnlinkingWaRepository
import dev.rosty.messages.wa.WaChatStates
import dev.rosty.messages.wa.WaChats
import dev.rosty.messages.wa.WaDownloads
import dev.rosty.messages.wa.WaMedia
import dev.rosty.messages.wa.WaOffline
import dev.rosty.messages.wa.WaRecentEmoji
import dev.rosty.messages.wa.WaRekeys
import dev.rosty.messages.wa.WaRemote
import dev.rosty.messages.wa.WaVoiceNotes
import dev.rosty.messages.wa.realWaDownloads
import dev.rosty.messages.wa.realWaOffline
import dev.rosty.messages.wa.realWaRekeys
import dev.rosty.messages.wa.realWaVoice
import dev.rosty.messages.wa.status.StatusFeed
import dev.rosty.people.AvatarResolver
import dev.rosty.people.LiveWaNames
import dev.rosty.people.MemoryLiveNameStore
import dev.rosty.people.PeopleIndex
import dev.rosty.people.PeopleSources
import dev.rosty.people.ProviderSource
import dev.rosty.platform.calllog.AndroidBlocklistRepository
import dev.rosty.platform.calllog.BlocklistRepository
import dev.rosty.platform.contacts.AndroidContactsRepository
import dev.rosty.platform.contacts.ContactsRepository
import dev.rosty.platform.identity.PhoneNumbers
import dev.rosty.platform.notify.ReminderRepositories
import dev.rosty.platform.sms.AndroidScheduledSmsRepository
import dev.rosty.platform.sms.AndroidSmsRepository
import dev.rosty.platform.sms.ScheduledSmsRepository
import dev.rosty.platform.sms.SmsQuery
import dev.rosty.platform.sms.SmsRepository
import dev.rosty.platform.system.permissions.AppPermissions
import dev.rosty.platform.system.permissions.PermissionGroup
import dev.rosty.platform.telephony.AndroidSimRepository
import dev.rosty.platform.telephony.SimRepository
import dev.rosty.shell.ShellContainer
import dev.rosty.wa.avatars.VaultAvatarPictures
import dev.rosty.wa.avatars.WaAvatars
import dev.rosty.wa.sync.WaBackoff
import dev.rosty.wa.sync.WaRequestBudget
import dev.rosty.wa.sync.WaRequestGate
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import java.io.File

/**
 * What Rosty Messages adds to the shared [ShellContainer] (ARCH 5.3). Every member is lazy and built by a `create*`
 * seam, so a cold path (a receiver, the FCM service) pays for what it touches and tests swap in fakes without a native
 * library.
 */
open class MessagesContainer(
    context: Context,
) : ShellContainer(context, AppPermissions.messages) {
    /** The SMS/MMS provider: threads, messages, send, delete. */
    val sms: SmsRepository by lazy { createSms() }

    /** Scheduled SMS alarms (AD-MSG6). */
    val scheduledSms: ScheduledSmsRepository by lazy { createScheduledSms() }

    /** The address book, for names and the New Conversation picker. */
    val contacts: ContactsRepository by lazy { createContacts() }

    /** The SIMs of a dual-SIM phone (the send chooser). */
    val sims: SimRepository by lazy { createSims() }

    /** Every messages decision the Rust core makes: inbox merge, timeline, spam, schedule, drafts, prefs. */
    val ops: MessagesOps by lazy { createOps() }

    /** The conversation tools (find, gallery, export, info, marks, stars, detection). */
    val chat: ChatOps by lazy { createChat() }

    val search: SearchOps by lazy { createSearch() }

    val sharedOps: SharedOps by lazy { createSharedOps() }

    val qr: QrOps by lazy { createQr() }

    /** `messages-prefs.json` and `drafts.json`. */
    val store: MessagesStore by lazy { MessagesStore(ops, scope) }

    /** E6-WA R4: the "Link previews" switch of the WhatsApp settings, on by default. */
    val linkPreviewSetting: dev.rosty.messages.wa.LinkPreviewSetting by lazy { createLinkPreviewSetting() }

    /** E6-WA R4: the message-action rules (mentions, links, message info) in Rust. */
    val waActionRules: dev.rosty.messages.wa.WaActionRules by lazy { createWaActionRules() }

    /** E6-WA R4: link cards made on the phone (the gateway never fetches a page). */
    val waLinks: dev.rosty.messages.wa.WaLinkPreviews by lazy {
        dev.rosty.messages.wa.WaLinkPreviews(
            dev.rosty.platform.web
                .HttpPagePreviewFetcher(),
            waActionRules,
            linkPreviewSetting,
        )
    }

    protected open fun createLinkPreviewSetting(): dev.rosty.messages.wa.LinkPreviewSetting =
        dev.rosty.messages.wa
            .PrefsLinkPreviewSetting(context)

    /**
     * E6-WA R5: the map pictures of place cards, from tiles in a small bounded cache under `cacheDir` (R6 owner
     * decision); null where no tile source can open (screenshots, tests).
     */
    val placeMaps: dev.rosty.messages.wa.rich.PlaceMaps? by lazy { createPlaceMaps() }

    protected open fun createPlaceMaps(): dev.rosty.messages.wa.rich.PlaceMaps? =
        dev.rosty.messages.wa.rich.PlaceMaps(
            dir = java.io.File(context.cacheDir, dev.rosty.messages.wa.rich.PlaceMaps.DIR),
            staticMap = { waActionRules.staticMap(it) },
        )

    protected open fun createWaActionRules(): dev.rosty.messages.wa.WaActionRules =
        dev.rosty.messages.wa
            .NativeWaActionRules(waOps)

    /** The home region (SIM, network, locale, else TR) that national numbers are normalized in. */
    val homeRegion: String by lazy { PhoneNumbers.homeRegion(context) }

    /** The people cache in memory (X.1): names and WhatsApp pictures by number, read without blocking. */
    val peopleIndex: PeopleIndex by lazy { PeopleIndex.forRegion(homeRegion) }

    /** Own photo, else the WhatsApp picture, else initials: the one place a Messages avatar is decided. */
    val avatarResolver: AvatarResolver by lazy { AvatarResolver(peopleIndex) }

    /** Whether this app holds the SMS role; [refreshSmsRole] re-reads it (the activity does so on every resume). */
    val smsRole: MutableStateFlow<Boolean> by lazy { MutableStateFlow(readSmsRole()) }

    fun refreshSmsRole() {
        smsRole.value = readSmsRole()
        smsReadable.value = readSmsReadable()
    }

    protected open fun readSmsRole(): Boolean = specialAccess.isRoleHeld(AppPermissions.ROLE_SMS)

    /** Whether `READ_SMS` is granted (the role grants it); re-read with the role on every resume. */
    val smsReadable: MutableStateFlow<Boolean> by lazy { MutableStateFlow(readSmsReadable()) }

    protected open fun readSmsReadable(): Boolean =
        context.checkSelfPermission(Manifest.permission.READ_SMS) == PackageManager.PERMISSION_GRANTED

    /** The address book and its Rust index (follows READ_CONTACTS). */
    val book: ContactBook by lazy {
        ContactBook(contacts, permissions.state(PermissionGroup.CONTACTS), search, scope)
    }

    /** WhatsApp names asked on demand for numbers no contact and no stored chat names (shared with Phone's rule). */
    val liveWaNames: LiveWaNames by lazy { createLiveWaNames() }

    /** The one name-order rule of every surface: contact, WhatsApp name (verified, push), number. */
    val names: PersonNames by lazy { createNames() }

    /** Every gateway call of the WhatsApp sync, outbox and Status (E6.4s); tests swap in a fake. */
    val waRemote: WaRemote by lazy { createWaRemote() }

    /** E6-WA R7: the blocklist, privacy, my profile and the status audience (WhatsApp, kept in the store). */
    val waAccount: dev.rosty.messages.wa.account.WaAccount by lazy {
        dev.rosty.messages.wa.account.WaAccount(
            waRemote,
            dev.rosty.messages.wa.account
                .StoreAccount { waOffline.session.value?.store },
            waOps,
            System::currentTimeMillis,
        )
    }

    /** E6-WA R7: a number's SMS or WhatsApp chat (New Conversation and the threads' "Switch to ..."). */
    val channels: dev.rosty.messages.compose.ChannelSwitch by lazy {
        dev.rosty.messages.compose.ChannelSwitch(sms, wa, waOps) {
            dev.rosty.platform.identity.PhoneNumbers
                .e164(it, homeRegion)
        }
    }

    /**
     * The gateway budget of the lazy sync (`plans/wa-vault.md` 14): 6 requests in the first 10 s after an unlock, 30 a
     * minute after, back-off with jitter, nothing while locked. Shared by the sync, media, Status and avatars.
     */
    val waGate: WaRequestGate by lazy {
        WaRequestGate(WaRequestBudget(System::currentTimeMillis), WaBackoff(System::currentTimeMillis))
    }

    /** WhatsApp drafts, in memory only since the vault (`plans/wa-vault.md` 13.5). */
    val waDrafts: MemoryWaDrafts by lazy { MemoryWaDrafts() }

    /**
     * Locks WhatsApp (`plans/wa-vault.md` 6): the one teardown path of this app, called by [waVault] (screen off, the
     * background timer, "Lock now", a reset). Nothing reaches the gateway after it starts, and the notifications that
     * show WhatsApp text go: from now on only the content-free notice counts new messages.
     *
     * The process is not ended (plan 6 asks for it "for a clean wipe"): Messages is the SMS app, and the same process
     * receives SMS and MMS, sends scheduled texts and plays a voice note; killing it could drop an MMS download or a
     * send in flight. The keys are zeroized by Rust (`vault.lock`), and the store, the RAM media and every cache of
     * WhatsApp text in Kotlin are dropped.
     */
    override suspend fun lockWhatsApp() {
        if (waOfflineOnce.isInitialized()) waOffline.lock() else lockedWhatsApp()
        MessagesNotifier.dismissAll(context, WaRekeys.tagOf(""))
    }

    /** Round 7a: the history file is written when the app leaves the foreground too (see [WaOffline.saveHistory]). */
    override suspend fun wentToBackground() {
        if (waOfflineOnce.isInitialized()) waOffline.saveHistory()
    }

    /** The vault was opened: the repository and the store may reach the gateway again (through the vault's key). */
    override suspend fun unlockedWhatsApp() {
        LockedWhatsAppNotice.clear(context)
        wa.unlock()
        waOffline.unlock()
        scope.launch { wa.gateway() }
    }

    /** "Forgot passphrase": the link and everything kept for it go, as an unlink does (`plans/wa-vault.md` 5). */
    override suspend fun forgetWhatsApp() {
        UnlinkingWaRepository(wa) { waOffline }.forget()
        // The cached tiles of place cards go whatever the unlink answered (R6 owner decision).
        placeMaps?.forget()
        waLinkHandover.onForget()
    }

    /**
     * The migration's part of Messages (`plans/wa-vault.md` round 6): the `wa:` drafts an earlier build kept in
     * `drafts.json` and the WhatsApp mutes in `messages-prefs.json` go, in memory and on disk, before Rust's wipe (so
     * no later write of the store puts them back). A WhatsApp mute itself lives in WhatsApp (the gateway's chat), which
     * the notifications follow; SMS drafts and mutes stay.
     */
    override suspend fun dropPlaintextLeftovers(): Boolean {
        // An unreadable `messages-prefs.json` is never overwritten: the migration tries again at the next start.
        if (store.load() !is Outcome.Ok || store.prefs.value == null) return false
        store.forgetThreads(WaRekeys.tagOf(""))
        val written = store.flush()
        store.prefs.value?.let { NotifyPolicy.current = NotifyPolicy.of(it) }
        return written
    }

    /** What [lockWhatsApp] tears down besides the store and its socket. */
    internal suspend fun lockedWhatsApp() {
        wa.lock()
        if (statusFeedOnce.isInitialized()) statusFeed.drop()
        waMediaIfMade?.forgetThumbs()
        waDrafts.clear()
        (avatars.pictures)?.clear()
        liveNamesMemory.clear()
        vaultOps.lock()
    }

    /** The WhatsApp names asked in this process (in memory since the vault). */
    private val liveNamesMemory = MemoryLiveNameStore()

    /** The offline store of the linked WhatsApp instance with its sync and outbox (E6.4s), following the link. */
    val waOffline: WaOffline get() = waOfflineOnce.value

    private val waOfflineOnce =
        lazy {
            createWaOffline().also { offline ->
                // A profile answer may name the LID of a number: the store learns the pair.
                avatars.onProfiles = { profiles -> scope.launch { offline.observe(profiles = profiles) } }
                offline.start()
            }
        }

    /** What is kept per WhatsApp chat outside the store follows a merge of two chats here, and nowhere else. */
    val waRekeys: WaRekeys by lazy { createWaRekeys() }

    /**
     * The key the chat of [jid] is stored under, for an id that comes from outside the store (a push, a hand-off). A
     * process that has not opened the store (a receiver) answers the id without its device and starts nothing.
     */
    suspend fun waKeyOf(jid: String): String =
        if (waOfflineOnce.isInitialized()) waOffline.keyOf(jid) else WaIds.bare(jid) ?: jid

    /** The WhatsApp Status updates, for the Status row and the viewer. */
    val statusFeed: StatusFeed get() = statusFeedOnce.value

    private val statusFeedOnce =
        lazy {
            StatusFeed(
                scope,
                waOffline,
                waRemote,
                java.io.File(context.cacheDir, "wa-status"),
                ram = waDownloads.ram,
                firstDelayMs = WaRequestBudget.BURST_WINDOW_MS,
                gate = waGate,
                visible = { waAccount.visible(it) },
            ).also { it.start() }
        }

    /** The system blocklist (shared with Phone); the default SMS app may write it. */
    val blocklist: BlocklistRepository by lazy { createBlocklist() }

    /** Spam rules, allow list and blocklist changes (E6.11, AD-MSG8). */
    val spamActions: SpamActions by lazy { SpamActions(store, ops, blocklist) }

    /** M47: passcode messages deleted 24 h after their code was copied. */
    val codeCleanup: CodeCleanup by lazy { createCodeCleanup() }

    /** The WhatsApp chats of the inbox and their actions, read from the offline store. */
    val waChats: WaChats by lazy { createWaChats() }

    /** The download queue of WhatsApp media: the store's rules and cap, this app's files (E6-WA R2). */
    val waDownloads: WaDownloads by lazy { realWaDownloads(this) }

    /** Thumbnails, downloads and the files to send of WhatsApp messages (E6.4b), kept through the store's LRU. */
    val waMedia: WaMedia get() = waMediaOnce.value

    private val waMediaOnce = lazy { WaMedia(waOffline, waRemote, waDownloads, System::currentTimeMillis) }

    /** [waMedia] when something already made it. */
    val waMediaIfMade: WaMedia? get() = if (waMediaOnce.isInitialized()) waMedia else null

    /** Who types or records a voice note in which WhatsApp chat right now, for the inbox rows (E6-WA R3). */
    val waChatStates: WaChatStates by lazy { WaChatStates(scope, waOffline.live).start() }

    /** The voice note player (M17): one note at a time. */
    val waVoice: WaVoiceNotes by lazy { realWaVoice(this) }

    /** The emoji used last for reactions (M49). */
    val waEmoji: WaRecentEmoji by lazy { WaRecentEmoji(java.io.File(context.filesDir, "recent-reactions.json")) }

    /** Where a reply typed into a notification goes while the UI is attached (E6.9). */
    val replies: ReplyRouter by lazy { createReplies() }

    /** The notifications the app makes while its process runs: WhatsApp from the event stream, the switches (E6.9). */
    val announcer: MessageAnnouncer get() = announcerOnce.value

    private val announcerOnce = lazy { createAnnouncer() }

    /** [announcer] when something already made it; a merge of two chats has nothing to move in one nobody uses. */
    val announcerIfMade: MessageAnnouncer? get() = if (announcerOnce.isInitialized()) announcer else null

    /** Scheduled send (E6.10, AD-MSG6): the local SMS queue with its alarms and the gateway's WhatsApp items. */
    val schedule: ScheduleCenter get() = scheduleOnce.value

    private val scheduleOnce = lazy { createSchedule() }

    /** [schedule] when something already made it. */
    val scheduleIfMade: ScheduleCenter? get() = if (scheduleOnce.isInitialized()) schedule else null

    /** Stars (E6.13): SMS/MMS in the prefs (M23), WhatsApp through the store's outbox (M10), and the Starred list. */
    val stars: StarCenter by lazy { createStars().also { it.start() } }

    /** "Remind me" on a message (M33): Rust's slots and payload, `:platform`'s alarms. */
    val reminders: RemindCenter by lazy { createReminders().also { it.start() } }

    protected open fun createStars(): StarCenter = realStarCenter(this)

    protected open fun createReminders(): RemindCenter =
        RemindCenter(chat, ReminderRepositories.messages(context), scope, System::currentTimeMillis)

    protected open fun createReplies(): ReplyRouter =
        ReplyRouter(
            sms = sms,
            wa = { jid, text -> waOffline.enqueue(jid, WaSyncAction.SendText(text)) },
            recipients = { thread -> withContext(Dispatchers.IO) { SmsQuery.addressesFor(context, thread) } },
            sim = { thread ->
                store.prefs.value
                    ?.simChoices
                    ?.get(thread)
            },
            now = System::currentTimeMillis,
        )

    protected open fun createAnnouncer(): MessageAnnouncer {
        val words = ResourceInboxWords(context.resources)
        return MessageAnnouncer(
            context,
            scope,
            AnnouncerSources(
                ops = ops,
                prefs = store.prefs,
                loadPrefs = { store.load() },
                live = waOffline.live,
                chatOf = { jid ->
                    withTimeoutOrNull(CHAT_LOOKUP_MS) { waChats.chats.first() }?.firstOrNull { it.jid == jid }
                },
                names = names,
                preview = { body -> waPreview(body, MessageMeta(), words) },
                pushWake = context.resources.getBoolean(R.bool.push_wake),
                now = System::currentTimeMillis,
                ownIds = {
                    (wa.linkState.value as? dev.rosty.wa.WaLinkState.Connected)
                        ?.status
                        ?.let { listOfNotNull(it.ownJid, it.ownLid) }
                        .orEmpty()
                },
            ),
        )
    }

    protected open fun createSchedule(): ScheduleCenter =
        ScheduleCenter(
            scope = scope,
            ops = ops,
            alarms = scheduledSms,
            remote = GatewayWaScheduleRemote(wa),
            live = waOffline.live,
            queue = FileQueueStore(context.noBackupFilesDir),
            now = System::currentTimeMillis,
            keyOf = { jid -> waOffline.keyOf(jid) },
        )

    protected open fun createLiveWaNames(): LiveWaNames =
        LiveWaNames(
            gateway = { wa.gateway() },
            e164 = { PhoneNumbers.e164(it, homeRegion) },
            scope = scope,
            // In memory since the vault (`plans/wa-vault.md` 13.5): a restart asks again.
            store = liveNamesMemory,
            onProfiles = { profiles -> if (waOfflineOnce.isInitialized()) waOffline.observe(profiles = profiles) },
        )

    protected open fun createNames(): PersonNames {
        val stored =
            StoredWaNames(
                // A receiver in a cold process names a sender without starting the WhatsApp sync.
                offline = { if (waOfflineOnce.isInitialized()) waOffline else null },
                key = { number -> PhoneNumbers.e164(number, homeRegion)?.filter(Char::isDigit) },
                scope = scope,
            )
        return PersonNames(
            contactName = { number -> book.owner(number)?.displayName },
            // The book (and the Rust index behind it) opens with the first lookup, not with the resolver.
            contactChanges = flow { emitAll(book.book) },
            live = LiveNames.of(liveWaNames, PacedAsks(scope, liveWaNames::ask)),
            stored = stored::of,
            readable = { number -> withContext(Dispatchers.Default) { PhoneNumbers.forReading(number, homeRegion) } },
            // A receiver in a cold process names a sender by the number its id carries, without opening the store.
            numbers = { jid -> if (waOfflineOnce.isInitialized()) waOffline.numbersOf(jid) else emptyList() },
            unknown = { context.getString(R.string.wa_user_unknown) },
        )
    }

    protected open fun createWaRemote(): WaRemote = GatewayWaRemote(wa, shareRepository = true)

    override fun createAvatars(): WaAvatars =
        WaAvatars(
            repo = wa,
            ops = waOps,
            dir = File(context.cacheDir, WaAvatars.DIR_NAME),
            scope = scope,
            pictures = VaultAvatarPictures(vaultOps),
            gate = waGate,
        )

    protected open fun createWaOffline(): WaOffline = realWaOffline(this, waRemote)

    protected open fun createWaChats(): WaChats = StoreWaChats(waOffline, waRemote, names)

    protected open fun createWaRekeys(): WaRekeys = realWaRekeys(this)

    @Volatile private var peopleStarted = false

    /**
     * Follows Contacts' people provider when it is installed (names and WhatsApp pictures it already synced). Without
     * Contacts the avatars fall back to [avatars] (the WhatsApp pictures of the chats). Idempotent.
     */
    fun startPeople() {
        synchronized(this) {
            if (peopleStarted) return
            peopleStarted = true
        }
        if (!PeopleSources.providerInstalled(context.packageManager)) return
        val source = ProviderSource(context.contentResolver)
        scope.launch { peopleIndex.attach(this, source) }
    }

    /** True once `Rust.init` has finished; the first call starts it (rule b). */
    open suspend fun rustReady(): Boolean {
        rust
        Rust.ready.first { it }
        return true
    }

    protected open fun createSms(): SmsRepository = AndroidSmsRepository(context, Dispatchers.IO)

    protected open fun createScheduledSms(): ScheduledSmsRepository =
        AndroidScheduledSmsRepository(context, Dispatchers.IO)

    protected open fun createContacts(): ContactsRepository = AndroidContactsRepository(context, Dispatchers.IO)

    protected open fun createSims(): SimRepository = AndroidSimRepository(context, Dispatchers.IO)

    protected open fun createOps(): MessagesOps = NativeMessagesOps(rust)

    protected open fun createBlocklist(): BlocklistRepository = AndroidBlocklistRepository(context, Dispatchers.IO)

    protected open fun createCodeCleanup(): CodeCleanup =
        CodeCleanup(
            file = java.io.File(context.noBackupFilesDir, CodeCleanup.FILE),
            sms = sms,
            roleHeld = { readSmsRole() },
            wake = { delay -> CodeCleanupWorker.schedule(context, delay) },
            now = SystemRostyClock::nowMillis,
        )

    protected open fun createChat(): ChatOps = NativeChatOps(rust)

    protected open fun createSearch(): SearchOps = NativeSearchOps(rust)

    protected open fun createSharedOps(): SharedOps = NativeSharedOps(rust)

    protected open fun createQr(): QrOps = NativeQrOps(rust)

    private companion object {
        const val CHAT_LOOKUP_MS = 2_000L
    }
}
