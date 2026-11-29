package dev.rosty.catalog

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performScrollToNode
import dev.rosty.testing.ShotTest
import dev.rosty.testing.assertReadable
import org.junit.Test

/**
 * A destructive tint on glass reaches 3:1 over the striped backdrop in both themes: the 'Delete' capsule label of
 * ButtonsPage 'Over a backdrop' and the glass trash glyph of the top icon row, measured in the rendered pixels.
 */
class GlassDestructiveContrastTest : ShotTest() {
    @Test
    fun destructiveLabelAndGlyphReadAt3OnGlass() {
        for (dark in listOf(false, true)) {
            composeFrame(dark = dark) { CatalogApp(initialPage = CatalogPage.Buttons) }
            advance(600)
            val density = compose.activity.resources.displayMetrics.density
            val image = compose.onRoot().captureToImage()
            // Top icon row: the trash glyph is the 20 dp icon centred in the 48 dp touch target.
            val trash = compose.onNode(hasContentDescription("Delete"), useUnmergedTree = true).getBoundsInRoot()
            val cx = (trash.left.value + trash.right.value) / 2
            val cy = (trash.top.value + trash.bottom.value) / 2
            val glyph = Rect((cx - 10) * density, (cy - 10) * density, (cx + 10) * density, (cy + 10) * density)
            assertReadable(image, glyph, 3.0, "dark=$dark trash glyph")

            val b = compose.onNodeWithText("Delete", useUnmergedTree = true).getBoundsInRoot()
            val label =
                Rect(
                    b.left.value * density,
                    b.top.value * density,
                    b.right.value * density,
                    b.bottom.value * density,
                )
            assertReadable(image, label, 3.0, "dark=$dark Delete label")
        }
    }
}
