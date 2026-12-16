package io.github.xuckless.parallax.chrome

import android.content.Context
import android.util.Size
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.xuckless.parallax.inlay.ComposeInlayView
import io.github.xuckless.parallax.inlay.SizeLimits
import io.github.xuckless.parallax.inlay.InlayMaterialTheme

class TabBarInlay(context: Context) : TabBarInlayBase(context) {
    /** The selected item's id. */
    private var shown by mutableStateOf("")

    override val view = ComposeInlayView(this) {
        InlayMaterialTheme(props.tintColor) {
            val insets = WindowInsets(bottom = props.bottomInset.dp)
            val current = props.items.find { it.id == shown }
            if (props.minimized && current != null) {
                FilledTonalIconButton(onClick = { tap(current) }, Modifier.windowInsetsPadding(insets)) {
                    ItemIcon(current, label = current.title)
                }
            } else {
                // Material 3's NavigationBar: the Expressive ShortNavigationBar (compose-bom 2026.06.01) laid out only
                // the first of six items in a GPUI row.
                NavigationBar(windowInsets = insets) {
                    for (item in props.items) {
                        NavigationBarItem(
                            selected = item.id == shown,
                            onClick = { tap(item) },
                            icon = { ItemIcon(item, label = null) },
                            label = { Text(item.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                            enabled = item.enabled,
                        )
                    }
                }
            }
        }
    }

    private fun tap(item: BarItem) {
        if (item.id == shown) {
            sendSelectedItemPressedAgainEvent(item.id)
        } else {
            shown = item.id
            sendItemSelectedEvent(item.id)
        }
    }

    override fun setSelectedItemId(selectedItemId: String) {
        shown = selectedItemId
    }

    /** Material's bar takes all the width it may, and Compose throws for one without end (in a GPUI row). */
    override fun measure(limits: SizeLimits): Size =
        super.measure(SizeLimits(limits.width ?: context.resources.displayMetrics.widthPixels, limits.height))
}
