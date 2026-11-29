package dev.rosty.platform.system

import java.util.Locale

/**
 * Names a country in the app's language from its ISO 3166 code (`"TR"` is "Türkiye" in Turkish, "Turkey" in English).
 * Rust answers the code (`calling_code.line` carries `iso`), the words come from the JDK's locale data.
 */
object CountryNames {
    /** The display name of [iso] in [locale]; `null` when [iso] is not a two-letter code the JDK knows. */
    fun display(
        iso: String?,
        locale: Locale,
    ): String? {
        val code = iso?.trim()?.uppercase(Locale.ROOT)?.takeIf { it.length == 2 } ?: return null
        // The JDK names an unassigned code "Unknown Region": only assigned codes (and Kosovo) get a name.
        if (code !in Locale.getISOCountries() && code != KOSOVO) return null
        val name = Locale("", code).getDisplayCountry(locale)
        // A code without data comes back as the code itself.
        return name.takeIf { it.isNotEmpty() && !it.equals(code, ignoreCase = true) }
    }

    private const val KOSOVO = "XK"
}
