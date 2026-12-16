// What a kind's Kotlin builds on, and the end Rust talks to (plugins/inlay/src/host/android.rs). How it fits together:
// docs/inlay-android.md.
// Ported from expo/exact host/android/canvas/src/main/java/dev/exact/canvas/NativeViewSizing.kt
// @ dab971559dfb6d46160f9fb068a512146c95b8cc (`InlayView.requestSize`). Copyright (c) 2026 650 Industries, Inc. (Expo).
// MIT, see third_party/exact/LICENSE.
package io.github.xuckless.parallax.inlay

import android.app.Activity
import android.content.Context
import android.graphics.RectF
import android.util.Log
import android.util.Size
import android.view.View
import android.view.View.MeasureSpec
import io.github.xuckless.parallax.ParallaxActivity
import io.github.xuckless.parallax.StaysInWindow
import java.lang.reflect.Constructor
import java.nio.ByteBuffer

internal const val TAG = "ParallaxInlay"

/**
 * Where an inlay is against the part of the window that can be seen. In the wire's order
 * (parallax::visibility_lifecycle).
 */
enum class ScreenProximity { Far, Near, Visible }

/** The room a view is offered, in device pixels; null is unbounded. */
class SizeLimits(val width: Int?, val height: Int?)

/**
 * The Kotlin end of one inlay or object. The generated `…Base` class decodes; a kind's class overrides what it needs.
 * Everything here but [sendEvent] runs on the main thread.
 */
abstract class InlayObject(val context: Context) {
    /** What Rust knows it by. 0 is a prototype, which only measures. */
    internal var id = 0
    internal lateinit var host: Host

    /** Rust drops events from an earlier generation: the view has changed hands since. */
    @Volatile internal var generation = 0

    /** Generated: the values whose bits are set follow in the spec's order; reads exactly those. */
    open fun applyProps(mask: Long, reader: WireReader) {}

    /** Generated. */
    open fun runCommand(index: Int, reader: WireReader) {}

    open fun screenProximityChanged(proximity: ScreenProximity) {}

    /** From the pool to another inlay: forget what the last one left (scroll, focus, highlights). */
    open fun resetForNextInlay() {}

    /** It goes: release every listener. */
    open fun willBeDestroyed() {}

    /** Event `index` of the spec, from any thread. */
    fun sendEvent(index: Int, write: (WireWriter) -> Unit = {}) {
        if (id != 0) host.emit(this, index, WireWriter().also(write).bytes())
    }

    /** The live view or object behind a handle prop. */
    fun liveInlay(id: Int): InlayObject? = host.inlays[id]
}

/** An inlay with a view of its own. */
abstract class InlayView(context: Context) : InlayObject(context) {
    /** Made once, with the inlay. */
    abstract val view: View

    /**
     * True for a kind that takes text, or anchors a popup or a menu to itself: in a scroll group it stays in the
     * Activity's window, up to a frame behind its hole, since the surface that moves with GPUI gets no keys and hides
     * its popups under GPUI. Dialogs are the Activity's and need nothing.
     */
    open val staysInActivityWindow: Boolean get() = false

    internal val compose: ComposeInlayView? get() = view as? ComposeInlayView

    /** The colour of what the app shows behind it, for whatever the view leaves see-through; transparent is none. */
    open fun setBackgroundColor(color: Int) = view.setBackgroundColor(color)

    /** The size, in device pixels, the view wants with its present props. Synchronous, and it may emit nothing. */
    open fun measure(limits: SizeLimits): Size {
        fun spec(limit: Int?) =
            limit?.let { MeasureSpec.makeMeasureSpec(it, MeasureSpec.AT_MOST) }
                ?: MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
        view.measure(spec(limits.width), spec(limits.height))
        return Size(view.measuredWidth, view.measuredHeight)
    }

    /** The first frame is on screen (a kind whose spec has `reports_first_frame`): its placeholder goes. */
    fun firstFrameDrawn() = sendEvent(FIRST_FRAME_DRAWN)

    /** The view cannot go on; its placeholder comes back. */
    fun viewFailed(why: String) = sendEvent(VIEW_FAILED) { it.string(why) }

    private var wanted: Size? = null

    private val report = Runnable {
        wanted?.let { size ->
            // Rust's scale factor is this density.
            val density = context.resources.displayMetrics.density.toDouble()
            sendEvent(WANTS_SIZE) {
                it.f64(size.width / density)
                it.f64(size.height / density)
            }
        }
    }

    /**
     * The view resized itself and wants these device pixels from now on. One report a frame, the last: never sent from
     * inside a measure, which Compose does not survive when the answer is another measure.
     */
    fun requestSize(width: Int, height: Int) {
        val size = Size(width, height)
        if (size == wanted) return
        wanted = size
        view.removeCallbacks(report)
        view.postOnAnimation(report)
    }

    internal val pictureForGlass by lazy { PictureForGlass(this) }

    internal fun end() {
        pictureForGlass.want(null)
        try {
            willBeDestroyed()
        } finally {
            compose?.disposeComposition()
        }
    }

    /** Another inlay's from here on. */
    internal fun renewed() {
        wanted = null
        compose?.renewed()
    }

    private companion object {
        // Every kind's events, above its own (wire.rs `event`).
        const val FIRST_FRAME_DRAWN = 0xff00
        const val WANTS_SIZE = 0xff01
        const val VIEW_FAILED = 0xff02
    }
}

/**
 * One app's inlays. Rust makes it once and calls it by name, on the main thread; `engine` is Rust's pointer for
 * [nativeEmit].
 */
internal class Host(private val engine: Long, private val application: Context) {
    /** By Rust's ids. */
    val inlays = HashMap<Int, InlayObject>()

    /** A kind's class name → its `(Context)` constructor. */
    private val kinds = HashMap<String, Constructor<out InlayObject>>()

    /** Any thread. */
    private external fun nativeEmit(engine: Long, id: Int, generation: Int, index: Int, bytes: ByteArray)

    fun emit(from: InlayObject, index: Int, bytes: ByteArray) =
        nativeEmit(engine, from.id, from.generation, index, bytes)

    /** Any thread. */
    private external fun nativeShowPictureForGlass(
        engine: Long,
        id: Int,
        pixels: ByteBuffer?,
        width: Int,
        height: Int,
        left: Float,
        top: Float,
        right: Float,
        bottom: Float,
    ): Boolean

    /**
     * The glass over `of` refracts these pixels from now on, `whole` being all of the view in fractions of them; null
     * for none. False when it has the same ones already. Any thread.
     */
    fun showPictureForGlass(of: InlayView, pixels: ByteBuffer?, size: Size, whole: RectF): Boolean =
        nativeShowPictureForGlass(
            engine, of.id, pixels, size.width, size.height, whole.left, whole.top, whole.right, whole.bottom,
        )

    /** Glass over the view needs a picture of this size of it from now on, or with 0 none. */
    fun wantPictureForGlass(id: Int, width: Int, height: Int) {
        val inlay = inlays[id] as? InlayView ?: return
        // GPUI in a native island draws into the window itself, so a copy of that would have the glass in it.
        if (inlay.context !is ParallaxActivity) return
        inlay.pictureForGlass.want(if (width == 0) null else Size(width, height))
    }

    /** Whether the app was built with the kind's class. */
    fun supports(kind: String): Boolean =
        try {
            kinds[kind] =
                Class.forName(kind, true, application.classLoader)
                    .asSubclass(InlayObject::class.java)
                    .getConstructor(Context::class.java)
            true
        } catch (_: ClassNotFoundException) {
            false
        }

    /** A view belongs to its window's Activity; an object outlives windows. */
    private fun make(kind: String, activity: Activity): InlayObject {
        val new = kinds[kind] ?: throw ClassNotFoundException(kind)
        val shown = InlayView::class.java.isAssignableFrom(new.declaringClass)
        return new.newInstance(if (shown) activity.owned() else application).also { it.host = this }
    }

    /** The new inlay's view; null for an object. */
    fun create(kind: String, id: Int, generation: Int, activity: Activity): View? {
        val inlay = make(kind, activity)
        inlay.id = id
        inlay.generation = generation
        val view = (inlay as? InlayView)?.let { shown ->
            // Any kind's view, whatever its class: NativeViews reads it.
            shown.view.also { it.tag = StaysInWindow { shown.staysInActivityWindow } }
        }
        // Last: a kind that throws is not made, and Rust, which hears so, never destroys it.
        inlays[id] = inlay
        return view
    }

    /** One frame's changes (wire.rs). The ids it destroyed, or null for none. */
    fun apply(batch: ByteBuffer): IntArray? {
        val from = WireReader(batch)
        val destroyed = ArrayList<Int>()
        try {
            while (!from.isEmpty) change(from, destroyed)
        } catch (error: UndecodableException) {
            // As the Rust host: a kind that read other bytes than it was sent, so nothing after it can be trusted.
            Log.e(TAG, "a batch that does not decode; its remaining changes are lost", error)
        }
        return if (destroyed.isEmpty()) null else destroyed.toIntArray()
    }

    /** The ids of every live inlay: after an `apply` that threw, the Rust host keeps the references of these only. */
    fun liveIds(): IntArray = inlays.keys.toIntArray()

    /** The next change. Throws only for one that does not decode: a kind's own failure is its inlay's alone. */
    private fun change(from: WireReader, destroyed: MutableList<Int>) {
        val code = from.u8()
        val id = from.u32()
        val inlay = inlays[id] ?: throw UndecodableException("op $code for no inlay $id")
        try {
            when (code) {
                1 -> {
                    inlay.applyProps(from.u64(), from)
                    (inlay as? InlayView)?.compose?.applied()
                }
                2 -> inlay.screenProximityChanged(ScreenProximity.entries[from.u8()])
                3 -> inlay.runCommand(from.u16(), from)
                4 -> {
                    inlay.generation = from.u32()
                    (inlay as? InlayView)?.renewed()
                    inlay.resetForNextInlay()
                }
                5 -> {
                    inlays.remove(id)
                    destroyed += id
                    if (inlay is InlayView) inlay.end() else inlay.willBeDestroyed()
                }
                6 -> {
                    val color = from.color()
                    (inlay as? InlayView)?.setBackgroundColor(color)
                }
                7 -> {
                    val dark = from.u8() == 1
                    (inlay as? InlayView)?.compose?.dark = dark
                }
                else -> throw UndecodableException("op $code")
            }
        } catch (error: Exception) {
            Log.e(TAG, "${inlay.javaClass.simpleName} failed on op $code", error)
            // A destroyed one is nobody's: nothing to tell.
            (inlays[id] as? InlayView)?.viewFailed(error.toString())
            // The generated `applyProps` and `runCommand` read every value before the kind's code runs, so after any
            // other failure the next change is where it should be.
            if (error is UndecodableException) throw error
        }
    }

    /**
     * The size, width in the upper half and height in the lower, in device pixels, that a view of `kind` with exactly
     * these props (every one) wants. A negative limit is unbounded. Asked of one prototype per kind and Activity, so no
     * live view is disturbed.
     */
    fun measure(kind: String, props: ByteBuffer, width: Int, height: Int, activity: Activity): Long {
        val prototype = activity.prototypes().inlays.getOrElse(kind) {
            // Its view is in the window before its props come, as a live one's is.
            (make(kind, activity) as InlayView).also { activity.prototypes().add(kind, it) }
        }
        prototype.compose?.disposeComposition()
        prototype.applyProps(-1L, WireReader(props))
        prototype.compose?.applied()
        val size = prototype.measure(SizeLimits(width.takeIf { it >= 0 }, height.takeIf { it >= 0 }))
        return (size.width.toLong() shl 32) or size.height.toLong()
    }
}
