// The pictures of a view that glass GPUI draws over it refracts, as GPUI can't read what another surface shows. Why it
// is done this way, and what it costs: docs/inlay-glass-android.md.
package io.github.xuckless.parallax.inlay

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.Rect
import android.graphics.RectF
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.util.Log
import android.util.Size
import android.view.PixelCopy
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import java.nio.ByteBuffer
import kotlin.coroutines.resume
import kotlin.coroutines.suspendCoroutine
import kotlin.math.ceil
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.android.asCoroutineDispatcher
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/** Milliseconds from one picture to the next, at least: 30 a second. */
private const val EVERY = 33L

/** A `SurfaceView` that showed the same this many times in a row is looked at only [EVERY_WHILE_STILL] milliseconds. */
private const val STILL_AFTER = 10
private const val EVERY_WHILE_STILL = 250L

private val main = MainScope()

/** Not the main thread: before Android 14 [PixelCopy] waits for the GPU on the thread that asks. */
private val copier by lazy { Handler(HandlerThread("ParallaxGlassPicture").apply { start() }.looper) }
private val copying by lazy { copier.asCoroutineDispatcher() }

/** Draws behind what is there: a surface under the hole its view cut in the window. */
private val BEHIND = Paint(Paint.FILTER_BITMAP_FLAG).apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_OVER) }

/** A view in its window, in device pixels: all of it, and the part the window's surface holds. */
private data class Place(val whole: Rect, val held: Rect)

/** Takes the pictures of [inlay]'s view while there is glass over it: [want]. Main thread. */
internal class PictureForGlass(private val inlay: InlayView) :
    ViewTreeObserver.OnPreDrawListener, View.OnAttachStateChangeListener {
    private val view get() = inlay.view

    /** The size that is enough for the glass; null while there is none. */
    private var wanted: Size? = null
    private var taking: Job? = null

    /** The place the window last drew the view at. */
    private var place: Place? = null

    /** The view was drawn anew, at this place: the last time counts, however many there were since the last picture. */
    private val drawn = Channel<Place>(Channel.CONFLATED)

    /** Pictures of this size from now on; null: no more. */
    fun want(size: Size?) {
        val before = wanted
        wanted = size
        when {
            size == null -> taking?.cancel()
            before == null -> {
                val last = taking
                taking = main.launch {
                    // The copy that was under way when the glass left: one at a time.
                    last?.join()
                    take()
                }
            }
            // The glass got clearer, or the view has another size.
            else -> place()?.let(drawn::trySend)
        }
    }

    private suspend fun take() {
        val copies = Copies(inlay)
        view.addOnAttachStateChangeListener(this)
        if (view.isAttachedToWindow) onViewAttachedToWindow(view)
        try {
            var next = place()
            var same = 0
            while (true) {
                val size = wanted ?: return
                val began = SystemClock.uptimeMillis()
                // Out of sight, or its Activity is: the next time it is drawn counts, wherever that is.
                val at = next.takeIf { view.isShown && view.windowVisibility == View.VISIBLE }
                if (at == null) place = null
                val surfaces = if (at == null) emptyList() else surfacesIn(view)
                if (at != null) {
                    val changed = withContext(copying) { copies.take(at, surfaces, size) }
                    same = if (changed) 0 else same + 1
                }
                delay(began + EVERY - SystemClock.uptimeMillis())
                // What a window draws is heard (onPreDraw); what a SurfaceView's producer draws into it is not.
                next = when {
                    surfaces.isEmpty() -> drawn.receive()
                    same < STILL_AFTER -> drawn.tryReceive().getOrNull() ?: at
                    else -> withTimeoutOrNull(EVERY_WHILE_STILL) { drawn.receive() } ?: at
                }
            }
        } finally {
            view.removeOnAttachStateChangeListener(this)
            if (view.isAttachedToWindow) onViewDetachedFromWindow(view)
        }
    }

    private fun place(): Place? {
        if (!view.isShown) return null
        val (x, y) = IntArray(2).also(view::getLocationInWindow)
        val whole = Rect(x, y, x + view.width, y + view.height)
        val held = Rect(0, 0, view.rootView.width, view.rootView.height)
        return if (held.intersect(whole)) Place(whole, held) else null
    }

    /** The window is about to draw: whether this view is in what changed. */
    override fun onPreDraw(): Boolean {
        val now = place()
        if (now != null && (now != place || view.isDirty)) {
            // Once the window's surface has the frame, which is drawn on another thread.
            if (Build.VERSION.SDK_INT >= 29) {
                view.viewTreeObserver.registerFrameCommitCallback { drawn.trySend(now) }
            } else {
                view.postOnAnimation { drawn.trySend(now) }
            }
        }
        place = now
        return true
    }

    // A view can move to its scroll group's window and back.
    override fun onViewAttachedToWindow(view: View) = view.viewTreeObserver.addOnPreDrawListener(this)

    override fun onViewDetachedFromWindow(view: View) = view.viewTreeObserver.removeOnPreDrawListener(this)
}

/** The surfaces under the window in [view], the frontmost first, and where each is in the window. */
private fun surfacesIn(view: View): List<Pair<SurfaceView, Rect>> = when {
    !view.isShown -> emptyList()
    view is SurfaceView -> {
        val (x, y) = IntArray(2).also(view::getLocationInWindow)
        listOf(view to Rect(x, y, x + view.width, y + view.height))
    }
    view is ViewGroup -> (view.childCount - 1 downTo 0).flatMap { surfacesIn(view.getChildAt(it)) }
    else -> emptyList()
}

/** The copies of one view and the memory they reuse. On [copying]. */
private class Copies(private val inlay: InlayView) {
    private var picture: Bitmap? = null
    private var surface: Bitmap? = null
    private var pixels = ByteBuffer.allocateDirect(0)
    private var toldProtected = false

    /** Shows the glass the view as it is now. Whether that is another picture than the last. */
    suspend fun take(at: Place, surfaces: List<Pair<SurfaceView, Rect>>, size: Size): Boolean {
        val (whole, held) = at
        val x = size.width.toFloat() / whole.width()
        val y = size.height.toFloat() / whole.height()
        val picture = picture.sized(held.width() * x, held.height() * y).also { picture = it }
        if (copied { copyWindow(held, picture, it) } != PixelCopy.SUCCESS) return false
        for ((source, place) in surfaces) {
            val to = RectF(
                (place.left - held.left) * x,
                (place.top - held.top) * y,
                (place.right - held.left) * x,
                (place.bottom - held.top) * y,
            )
            val surface = surface.sized(to.width(), to.height()).also { surface = it }
            when (copied { PixelCopy.request(source, surface, it, copier) }) {
                PixelCopy.SUCCESS -> Canvas(picture).drawBitmap(surface, null, to, BEHIND)
                PixelCopy.ERROR_SOURCE_INVALID -> return protected()
                // It has no picture yet: what the window shows there is right.
                else -> {}
            }
        }
        if (pixels.capacity() < picture.byteCount) pixels = ByteBuffer.allocateDirect(picture.byteCount)
        pixels.rewind()
        picture.copyPixelsToBuffer(pixels)
        // All of the view, in fractions of the part there is a picture of.
        return inlay.host.showPictureForGlass(
            inlay,
            pixels,
            Size(picture.width, picture.height),
            RectF(
                (whole.left - held.left).toFloat() / held.width(),
                (whole.top - held.top).toFloat() / held.height(),
                (whole.right - held.left).toFloat() / held.width(),
                (whole.bottom - held.top).toFloat() / held.height(),
            ),
        )
    }

    /** The surface of the window the view is in, without the ones above and below it: GPUI's is above. */
    private fun copyWindow(from: Rect, to: Bitmap, done: PixelCopy.OnPixelCopyFinishedListener) {
        if (Build.VERSION.SDK_INT >= 34) {
            // Also of a scroll group's surface, which is a window of no Activity.
            val request = PixelCopy.Request.Builder.ofWindow(inlay.view).setSourceRect(from).setDestinationBitmap(to)
            PixelCopy.request(request.build(), copier::post) { done.onPixelCopyFinished(it.status) }
        } else {
            PixelCopy.request((inlay.context as Activity).window, from, to, done, copier)
        }
    }

    /** Nobody may read a protected video: the glass has its fallback colour. */
    private fun protected(): Boolean {
        if (!toldProtected) Log.i(TAG, "${inlay.javaClass.simpleName} is protected: glass over it shows a plain colour")
        toldProtected = true
        inlay.host.showPictureForGlass(inlay, null, Size(0, 0), RectF())
        return false
    }
}

/** What [PixelCopy] answered. */
private suspend fun copied(request: (PixelCopy.OnPixelCopyFinishedListener) -> Unit): Int = suspendCoroutine { answer ->
    try {
        request { answer.resume(it) }
    } catch (_: IllegalArgumentException) {
        // The surface went a moment ago.
        answer.resume(PixelCopy.ERROR_SOURCE_NO_DATA)
    }
}

/** This bitmap at another size, a new one when it is too small. */
private fun Bitmap?.sized(width: Float, height: Float): Bitmap {
    val w = ceil(width).toInt().coerceAtLeast(1)
    val h = ceil(height).toInt().coerceAtLeast(1)
    if (this == null || allocationByteCount < w * h * 4) return Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
    if (this.width != w || this.height != h) reconfigure(w, h, Bitmap.Config.ARGB_8888)
    return this
}
