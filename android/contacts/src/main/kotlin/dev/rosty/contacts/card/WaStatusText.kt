package dev.rosty.contacts.card

import dev.rosty.contacts.R
import dev.rosty.core.model.contacts.WaStatus
import dev.rosty.core.model.phone.LocaleTime
import dev.rosty.design.text.UiText
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

private const val MS_PER_S = 1000L

/**
 * The words of the card's WhatsApp line. Rust answers a kind ([WaStatus]); the phone's language is spoken here, so a
 * Turkish phone reads "WhatsApp'ta" and "son görülme bugün 16:13", never an English sentence from the core.
 * "Last seen" is worded from the instant in the phone's own offset ([LocaleTime.tzOffsetS]) and clock style.
 */
internal fun waStatusText(
    status: WaStatus,
    nowMs: Long,
    time: LocaleTime,
    locale: Locale,
): UiText =
    when (status.kind) {
        WaStatus.ONLINE -> {
            UiText.Res(R.string.contacts_wa_online)
        }

        WaStatus.LAST_SEEN -> {
            status.atMs?.let { lastSeen(it, nowMs, time, locale) }
                ?: UiText.Res(R.string.contacts_wa_on)
        }

        WaStatus.CHECKING -> {
            UiText.Res(R.string.contacts_wa_checking)
        }

        WaStatus.NOT_ON_WHATSAPP -> {
            UiText.Res(R.string.contacts_wa_not_on)
        }

        WaStatus.CHECK_FAILED -> {
            UiText.Res(R.string.contacts_wa_check_failed)
        }

        WaStatus.NEEDS_COUNTRY_CODE -> {
            UiText.Res(R.string.contacts_wa_needs_country_code)
        }

        else -> {
            UiText.Res(R.string.contacts_wa_on)
        }
    }

private fun lastSeen(
    atMs: Long,
    nowMs: Long,
    time: LocaleTime,
    locale: Locale,
): UiText {
    val zone = ZoneOffset.ofTotalSeconds(time.tzOffsetS)
    val at = Instant.ofEpochMilli(atMs).atZone(zone)
    val clockPattern = if (time.format.hour12) "h:mm a" else "HH:mm"
    val clock = DateTimeFormatter.ofPattern(clockPattern, locale).format(at)
    val days =
        Instant
            .ofEpochMilli(nowMs)
            .atZone(zone)
            .toLocalDate()
            .toEpochDay() - at.toLocalDate().toEpochDay()
    return when (days) {
        0L -> {
            UiText.Res(R.string.contacts_wa_last_seen_today, listOf(clock))
        }

        1L -> {
            UiText.Res(R.string.contacts_wa_last_seen_yesterday, listOf(clock))
        }

        else -> {
            val date = DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(locale).format(at)
            UiText.Res(R.string.contacts_wa_last_seen_date, listOf(date, clock))
        }
    }
}
