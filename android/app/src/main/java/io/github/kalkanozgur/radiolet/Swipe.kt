package io.github.kalkanozgur.radiolet

import android.annotation.SuppressLint
import android.content.Context
import android.os.Build
import android.util.AttributeSet
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.ViewConfiguration
import android.view.WindowInsets
import android.widget.FrameLayout
import kotlin.math.abs

/** Horizontal page turn on a song list or its empty text without following the finger. */
class SwipeFrame @JvmOverloads constructor(context: Context, attrs: AttributeSet? = null) : FrameLayout(context, attrs) {
    /** +1 for the next page (left swipe), -1 for the previous one. Null leaves all touches untouched. */
    var swiped: ((Int) -> Unit)? = null

    private val density = resources.displayMetrics.density
    private val config = ViewConfiguration.get(context)
    private val slop = config.scaledTouchSlop
    private val flingSpeed = maxOf(config.scaledMinimumFlingVelocity.toFloat(), 400f * density)
    private val maxFling = config.scaledMaximumFlingVelocity.toFloat()
    private val minDistance = 48f * density
    private val fallbackEdge = (24f * density).toInt()
    private val place = IntArray(2)
    private val rootPlace = IntArray(2)

    private var tracking = false
    private var locked = false
    private var pointerId = MotionEvent.INVALID_POINTER_ID
    private var startX = 0f
    private var startY = 0f
    private var velocity: VelocityTracker? = null

    fun cancel() = stop()

    override fun requestDisallowInterceptTouchEvent(disallowIntercept: Boolean) {
        if (disallowIntercept && !locked) stop()
        super.requestDisallowInterceptTouchEvent(disallowIntercept)
    }

    override fun onInterceptTouchEvent(event: MotionEvent): Boolean {
        if (swiped == null) return false
        return when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                start(event)
                false
            }
            MotionEvent.ACTION_MOVE -> move(event)
            MotionEvent.ACTION_POINTER_DOWN, MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                stop()
                false
            }
            else -> false
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (swiped == null) return false
        return when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                // Empty text is not clickable, so consume DOWN here to keep receiving moves.
                start(event)
                tracking
            }
            MotionEvent.ACTION_MOVE -> {
                move(event)
                tracking
            }
            MotionEvent.ACTION_POINTER_DOWN -> {
                stop()
                false
            }
            MotionEvent.ACTION_UP -> {
                finish(event)
                true
            }
            MotionEvent.ACTION_CANCEL -> {
                stop()
                false
            }
            else -> tracking
        }
    }

    override fun onDetachedFromWindow() {
        stop()
        super.onDetachedFromWindow()
    }

    private fun start(event: MotionEvent) {
        stop()
        if (swiped == null || event.pointerCount != 1 || inEdge(event.x)) return
        tracking = true
        pointerId = event.getPointerId(0)
        startX = event.x
        startY = event.y
        velocity = VelocityTracker.obtain().also { it.addMovement(event) }
    }

    private fun move(event: MotionEvent): Boolean {
        if (!tracking) return false
        val index = event.findPointerIndex(pointerId)
        if (index < 0) {
            stop()
            return false
        }
        velocity?.addMovement(event)
        if (locked) return true
        val dx = event.getX(index) - startX
        val dy = event.getY(index) - startY
        if (abs(dx) > slop || abs(dy) > slop) {
            if (abs(dx) > 1.5f * abs(dy)) {
                locked = true
                return true
            }
            stop()
        }
        return false
    }

    private fun finish(event: MotionEvent) {
        if (!tracking) return
        val index = event.findPointerIndex(pointerId)
        if (index >= 0) {
            velocity?.addMovement(event)
            val dx = event.getX(index) - startX
            val dy = event.getY(index) - startY
            if (!locked && (abs(dx) > slop || abs(dy) > slop) && abs(dx) > 1.5f * abs(dy)) locked = true
            if (locked) {
                velocity?.computeCurrentVelocity(1000, maxFling)
                val vx = velocity?.getXVelocity(pointerId) ?: 0f
                val by = direction(dx, vx)
                stop()
                if (by != 0) swiped?.invoke(by)
                return
            }
        }
        stop()
    }

    private fun direction(dx: Float, vx: Float): Int {
        val threshold = maxOf(minDistance, width * 0.2f)
        val fast = abs(vx) >= flingSpeed && abs(dx) > slop && (vx < 0f) == (dx < 0f)
        return when {
            abs(dx) >= threshold -> if (dx < 0f) 1 else -1
            fast -> if (vx < 0f) 1 else -1
            else -> 0
        }
    }

    private fun edgeInsets(): Pair<Int, Int> {
        val insets = rootWindowInsets ?: return fallbackEdge to fallbackEdge
        return when {
            Build.VERSION.SDK_INT >= 30 -> insets.getInsets(WindowInsets.Type.systemGestures()).let { it.left to it.right }
            Build.VERSION.SDK_INT >= 29 -> {
                @Suppress("DEPRECATION")
                val gesture = insets.systemGestureInsets
                gesture.left to gesture.right
            }
            else -> fallbackEdge to fallbackEdge
        }
    }

    private fun inEdge(x: Float): Boolean {
        val (left, right) = edgeInsets()
        getLocationOnScreen(place)
        val root = rootView
        root.getLocationOnScreen(rootPlace)
        val touch = place[0] + x
        return touch - rootPlace[0] < left || rootPlace[0] + root.width - touch < right
    }

    private fun stop() {
        tracking = false
        locked = false
        pointerId = MotionEvent.INVALID_POINTER_ID
        velocity?.recycle()
        velocity = null
    }
}
