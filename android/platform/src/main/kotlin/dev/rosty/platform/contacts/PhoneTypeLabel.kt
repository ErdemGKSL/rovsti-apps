package dev.rosty.platform.contacts

import android.content.Context
import android.provider.ContactsContract.CommonDataKinds.Phone
import androidx.annotation.StringRes
import dev.rosty.platform.R

/**
 * The words for a number's provider type ("Mobile", "Work", ...), in the app's language.
 *
 * `Phone.getTypeLabel` answers in the system resources' language, which is English on some ROMs even when the phone is
 * Turkish, so the label of a number without a custom label comes from our own `phone_type_*` strings. A label the
 * owner typed (a custom type) is shown as typed. Fixed once here, at the source, so Phone, Messages and Contacts show
 * the same word.
 */
object PhoneTypeLabel {
    /** The string of a provider type, or `null` for a custom type (its label is the owner's own text). */
    @StringRes
    fun resOf(type: Int): Int? =
        when (type) {
            Phone.TYPE_HOME -> R.string.phone_type_home
            Phone.TYPE_MOBILE -> R.string.phone_type_mobile
            Phone.TYPE_WORK -> R.string.phone_type_work
            Phone.TYPE_FAX_WORK -> R.string.phone_type_fax_work
            Phone.TYPE_FAX_HOME -> R.string.phone_type_fax_home
            Phone.TYPE_PAGER -> R.string.phone_type_pager
            Phone.TYPE_CALLBACK -> R.string.phone_type_callback
            Phone.TYPE_CAR -> R.string.phone_type_car
            Phone.TYPE_COMPANY_MAIN -> R.string.phone_type_company_main
            Phone.TYPE_ISDN -> R.string.phone_type_isdn
            Phone.TYPE_MAIN -> R.string.phone_type_main
            Phone.TYPE_OTHER_FAX -> R.string.phone_type_other_fax
            Phone.TYPE_RADIO -> R.string.phone_type_radio
            Phone.TYPE_TELEX -> R.string.phone_type_telex
            Phone.TYPE_TTY_TDD -> R.string.phone_type_tty_tdd
            Phone.TYPE_WORK_MOBILE -> R.string.phone_type_work_mobile
            Phone.TYPE_WORK_PAGER -> R.string.phone_type_work_pager
            Phone.TYPE_ASSISTANT -> R.string.phone_type_assistant
            Phone.TYPE_MMS -> R.string.phone_type_mms
            Phone.TYPE_CUSTOM -> null
            else -> R.string.phone_type_other
        }

    /** The label of a number row: the custom text as typed, else the type's word; `null` when there is nothing. */
    fun of(
        context: Context,
        type: Int,
        custom: String?,
    ): String? {
        val typed = custom?.trim()?.takeIf { it.isNotEmpty() }
        if (typed != null && type == Phone.TYPE_CUSTOM) return typed
        return resOf(type)?.let { context.getString(it) }
    }
}
