package dev.rosty.testing

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Attribution gate for ported source (E8.5, CLAUDE.md licence rule). Reads every `android/<module>/src/main` source:
 *  - a file that says it was ported from glisse carries the exact glisse header line within its first lines;
 *  - a file that says "Ported from Convx" carries the full form with an original path;
 *  - every file under `design/.../backdrop/` keeps an upstream header (Kyant0 Apache-2.0 or the Convx GPL-3.0 one).
 * The `check*` functions are plain string rules, so the negative cases are tested on header-less samples below.
 */
class SourceHeadersTest {
    private val glisseHeader =
        "Portions ported from glisse (https://github.com/0kzh/glisse), MIT License, Copyright (c) 2026 Kelvin Zhang"
    private val convxForm =
        Regex("""Ported from Convx \(https://github\.com/cosmictaserdev-creator/Convx\), GPL-3\.0, [\w./-]+\.\w+""")

    private fun androidRoot(): File {
        var dir: File? = File("").absoluteFile
        while (dir != null) {
            if (File(dir, "settings.gradle.kts").exists() && File(dir, "design").isDirectory) return dir
            dir = dir.parentFile
        }
        error("android/ root not found from ${File("").absolutePath}")
    }

    private fun mainSources(): List<File> =
        androidRoot().listFiles { f -> f.isDirectory }.orEmpty().flatMap { module ->
            File(module, "src/main")
                .walkTopDown()
                .filter { it.isFile && it.extension in setOf("kt", "agsl", "java") }
                .toList()
        }

    private fun head(
        text: String,
        lines: Int,
    ): String = text.lineSequence().take(lines).joinToString("\n")

    /** Null when fine, else the reason. */
    private fun checkGlisse(text: String): String? =
        when {
            !Regex("""(?i)ported (from|to)[^\n]*glisse|glisse[^\n]*ported""").containsMatchIn(head(text, 12)) -> null
            glisseHeader !in head(text, 12) -> "claims glisse code but lacks the exact glisse header line"
            else -> null
        }

    private fun checkConvx(text: String): String? =
        when {
            "Ported from Convx" !in text -> null
            !convxForm.containsMatchIn(text) -> "'Ported from Convx' without '(url), GPL-3.0, <original path>'"
            else -> null
        }

    private fun checkBackdrop(text: String): String? {
        val top = head(text, 30)
        val apache =
            ("Apache License" in top && "Kyant0" in top) ||
                ("Copyright" in top && "SPDX-License-Identifier: Apache-2.0" in top)
        val gpl = "Licensed under GPL-3.0" in top
        return if (apache || gpl) null else "backdrop file without its upstream Apache-2.0 or Convx GPL-3.0 header"
    }

    private fun problems(
        file: File,
        check: (String) -> String?,
    ): String? = check(file.readText())?.let { "${file.relativeTo(androidRoot())}: $it" }

    @Test
    fun glisseFilesCarryTheExactHeader() {
        val bad = mainSources().mapNotNull { problems(it, ::checkGlisse) }
        assertTrue("glisse headers:\n${bad.joinToString("\n")}", bad.isEmpty())
    }

    @Test
    fun convxFilesCarryTheFullAttribution() {
        val bad = mainSources().mapNotNull { problems(it, ::checkConvx) }
        assertTrue("Convx attribution:\n${bad.joinToString("\n")}", bad.isEmpty())
    }

    @Test
    fun backdropFilesKeepTheirUpstreamHeader() {
        val files = mainSources().filter { "/design/backdrop/" in it.invariantSeparatorsPath }
        assertTrue("backdrop sources not found", files.size > 20)
        val bad = files.mapNotNull { problems(it, ::checkBackdrop) }
        assertTrue("backdrop headers:\n${bad.joinToString("\n")}", bad.isEmpty())
    }

    @Test
    fun theScanSeesThePortedFiles() {
        val all = mainSources()
        assertTrue(all.count { glisseHeader in it.readText() } >= 10)
        assertTrue(all.count { convxForm.containsMatchIn(it.readText()) } >= 100)
    }

    @Test
    fun aHeaderLessCopyFails() {
        val body = "package dev.rosty.design\n\nfun spring() = 1\n"
        assertEquals(null, checkGlisse(body))
        val claimsGlisse = "// Ported from glisse spring.ts\n$body"
        assertTrue(checkGlisse(claimsGlisse) != null)
        assertEquals(null, checkGlisse("// $glisseHeader\n$body"))

        val claimsConvx = "/* Ported from Convx. */\n$body"
        assertTrue(checkConvx(claimsConvx) != null)
        val noPath = "// Ported from Convx (https://github.com/cosmictaserdev-creator/Convx), GPL-3.0, \n$body"
        assertTrue(checkConvx(noPath) != null)
        val full =
            "// Ported from Convx (https://github.com/cosmictaserdev-creator/Convx), GPL-3.0, app/src/Foo.kt\n$body"
        assertEquals(null, checkConvx(full))

        assertTrue(checkBackdrop(body) != null)
        assertFalse(checkBackdrop("/*\n * Vendored from Kyant0/backdrop\n * Apache License 2.0\n */\n$body") != null)
        assertEquals(null, checkBackdrop("/**\n * Convx Project (C) 2026\n * Licensed under GPL-3.0\n */\n$body"))
    }
}
