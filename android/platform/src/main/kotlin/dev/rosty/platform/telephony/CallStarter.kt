package dev.rosty.platform.telephony

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri

/**
 * Places a cellular call from a screen that is not the phone app (the Contacts card's Call capsule). With CALL_PHONE
 * granted it starts `ACTION_CALL`, so one tap calls; without it the caller asks for the permission once and calls on a
 * grant. A refusal, a `SecurityException` or a missing handler falls back to `ACTION_DIAL` (the dialer shows the
 * number), which needs no permission.
 *
 * [granted] and [launch] are seams: the app passes the context's permission check and `startActivity`, a test passes
 * fakes.
 */
class CallStarter(
    private val granted: () -> Boolean,
    private val launch: (Intent) -> Unit,
) {
    constructor(context: Context) : this(
        granted = { context.checkSelfPermission(Manifest.permission.CALL_PHONE) == PackageManager.PERMISSION_GRANTED },
        launch = { context.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) },
    )

    /** What [call] did. */
    enum class Outcome {
        /** `ACTION_CALL` was started. */
        Placed,

        /** CALL_PHONE is not granted: nothing started; ask for it, then call again. */
        NeedsPermission,

        /** `ACTION_CALL` failed and the dialer was opened instead (the caller says so). */
        Dialer,
    }

    /** Calls [number] at once when allowed. */
    fun call(number: String): Outcome {
        if (!granted()) return Outcome.NeedsPermission
        return try {
            launch(callIntent(number))
            Outcome.Placed
        } catch (_: SecurityException) {
            fallback(number)
        } catch (_: ActivityNotFoundException) {
            fallback(number)
        }
    }

    /** Opens the dialer on [number]. False when nothing handles it. */
    fun dial(number: String): Boolean =
        try {
            launch(dialIntent(number))
            true
        } catch (_: ActivityNotFoundException) {
            false
        } catch (_: SecurityException) {
            false
        }

    private fun fallback(number: String): Outcome {
        dial(number)
        return Outcome.Dialer
    }

    companion object {
        const val PERMISSION = Manifest.permission.CALL_PHONE

        fun callIntent(number: String): Intent = Intent(Intent.ACTION_CALL, Uri.fromParts("tel", number, null))

        fun dialIntent(number: String): Intent = Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", number, null))
    }
}
