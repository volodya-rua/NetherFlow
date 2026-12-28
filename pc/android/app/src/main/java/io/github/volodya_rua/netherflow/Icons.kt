// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.Spacer

// The app's own icons: the computer's drawings (pc/src/icons.rs), by the same names. S a stroked path, F a filled one, W
// a stroked one with a width of its own; C a circle, R a rounded rect.
class Ic(val w: Float, val h: Float, val sw: Float, val round: Boolean, vararg val parts: Piece)
class Piece(val fill: Boolean, val sw: Float, val path: Path)

private fun p(d: String): Path = androidx.compose.ui.graphics.vector.PathParser().parsePathString(d).toPath().asAndroidPath()
private fun S(d: String) = Piece(false, 0f, p(d))
private fun F(d: String) = Piece(true, 0f, p(d))
private fun W(d: String, w: Float) = Piece(false, w, p(d))
private fun circle(x: Float, y: Float, r: Float) = Path().apply { addCircle(x, y, r, Path.Direction.CW) }
private fun rect(x: Float, y: Float, w: Float, h: Float, r: Float) = Path().apply { addRoundRect(RectF(x, y, x + w, y + h), r, r, Path.Direction.CW) }
private fun SC(x: Float, y: Float, r: Float) = Piece(false, 0f, circle(x, y, r))
private fun FC(x: Float, y: Float, r: Float) = Piece(true, 0f, circle(x, y, r))
private fun SR(x: Float, y: Float, w: Float, h: Float, r: Float) = Piece(false, 0f, rect(x, y, w, h, r))
private fun FR(x: Float, y: Float, w: Float, h: Float, r: Float) = Piece(true, 0f, rect(x, y, w, h, r))

/** An icon by its name, `size` across, in a colour read as it's drawn. */
@Composable
fun Icon(name: String, size: Dp, modifier: Modifier = Modifier, color: () -> Color) {
    if (name !in ICONS) return
    Spacer(modifier.size(size).drawBehind { icon(name, center, this.size.minDimension, color()) })
}

private val pen = Paint(Paint.ANTI_ALIAS_FLAG) // (drawn with on the screen's own thread alone)

/** … round `c`; `w`: its strokes' width, in its own 24ths (0: as it is). */
fun DrawScope.icon(name: String, at: Offset, size: Float, color: Color, w: Float = 0f) {
    val ic = ICONS[name] ?: return
    val k = size / maxOf(ic.w, ic.h)
    pen.color = color.toArgb()
    pen.strokeCap = if (ic.round) Paint.Cap.ROUND else Paint.Cap.BUTT
    pen.strokeJoin = if (ic.round) Paint.Join.ROUND else Paint.Join.MITER
    drawIntoCanvas {
        val c = it.nativeCanvas
        c.save()
        c.translate(at.x - ic.w * k / 2, at.y - ic.h * k / 2)
        c.scale(k, k)
        for (x in ic.parts) {
            pen.style = if (x.fill) Paint.Style.FILL else Paint.Style.STROKE
            pen.strokeWidth = if (x.sw > 0) x.sw else if (w > 0) w else ic.sw
            c.drawPath(x.path, pen)
        }
        if (name == "BACK10" || name == "FWD10") { // (its seconds in its middle)
            pen.style = Paint.Style.FILL; pen.textSize = 8.2f; pen.textAlign = Paint.Align.CENTER; pen.typeface = android.graphics.Typeface.DEFAULT_BOLD
            c.drawText("${Ui.now?.jump ?: 10}", 12f, 15.6f, pen)
        }
        c.restore()
    }
}

val ICONS: Map<String, Ic> by lazy { mapOf(
    // (the phone's own: Home's house, the moods' moon, a page's Back)
    "HOUSE" to Ic(24f, 24f, 1.5f, true, S("M4 10.5L12 4l8 6.5V19a1.2 1.2 0 0 1-1.2 1.2H5.2A1.2 1.2 0 0 1 4 19zM9.6 20v-5.4h4.8V20")),
    "LOOK" to Ic(24f, 24f, 1.7f, true, S("M12 3.2a8.8 8.8 0 1 0 0 17.6c1.5 0 2.2-1 2.2-2.1 0-1-.8-1.5-.8-2.5 0-1 .8-1.7 1.9-1.7h2.2c2 0 3.3-1.4 3.3-3.4 0-4.4-3.9-7.9-8.8-7.9z"), FC(8f, 10f, 1.2f), FC(12f, 7.4f, 1.2f), FC(16f, 9.4f, 1.2f)),
    "INFO" to Ic(24f, 24f, 1.7f, true, SC(12f, 12f, 8.8f), S("M12 11v5"), FC(12f, 7.9f, 1.05f)),
    "ARROW" to Ic(24f, 24f, 1.9f, true, S("M20 12H4.5M10 6.5L4.5 12l5.5 5.5")),
    "OUT" to Ic(24f, 24f, 1.7f, true, S("M13.5 4.5H19.5V10.5M19.5 4.5L11 13"), S("M17.5 14v4.5a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1H10")),
    "STAR" to Ic(24f, 24f, 1.7f, true, S("M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z")),
    "STARRED" to Ic(24f, 24f, 1.7f, true, F("M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z"), S("M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z")),
    "CLOCK" to Ic(24f, 24f, 1.7f, true, SC(12f, 12f, 8.5f), S("M12 7.5V12l3 2")),
    "LOOP" to Ic(24f, 24f, 1.7f, true, S("M4.5 12.5V11a3.5 3.5 0 0 1 3.5-3.5h11M19.5 11.5V13a3.5 3.5 0 0 1-3.5 3.5H5"), S("M16 4.5l3 3-3 3M8 13.5l-3 3 3 3")),
    "LINES" to Ic(24f, 24f, 1.7f, true, S("M4 7h16M4 12h16M4 17h9"), SC(18f, 17f, 1.6f)),
    "STORY" to Ic(24f, 24f, 1.7f, true, SR(6f, 2.5f, 12f, 19f, 2.5f), SC(12f, 10.5f, 3.2f), S("M9 16.5h6")),
    "MOON" to Ic(24f, 24f, 1.5f, true, S("M19.6 14.2A8 8 0 1 1 9.8 4.4a6.6 6.6 0 0 0 9.8 9.8z")),
    "HOME" to Ic(24.0f, 24.0f, 1.5f, true, S("M14.5 5.5L8 12l6.5 6.5")),
    "SEARCH" to Ic(24.0f, 24.0f, 1.5f, true, SC(10.5f, 10.5f, 7.0f), S("M15.6 15.6L21 21M7.5 9.5v2M10.5 7.5v6M13.5 9v3")),
    "LIBRARY" to Ic(24.0f, 24.0f, 1.5f, true, S("M14.5 5.16a7 7 0 0 1 0 13.68M14.5 7.76a4.5 4.5 0 0 1 0 8.48"), SR(2.5f, 4.5f, 12.0f, 15.0f, 1.5f), S("M6 15.5h5")),
    "TOGETHER" to Ic(24.0f, 24.0f, 1.5f, true, SC(9.0f, 8.0f, 3.2f), S("M3 19.5c.6-3.3 3-5.2 6-5.2s5.4 1.9 6 5.2"), SC(17.0f, 9.0f, 2.5f), S("M16.5 14.3c2.4.2 4.1 1.9 4.6 4.7")),
    "CAST" to Ic(24.0f, 24.0f, 1.5f, true, SR(2.5f, 4.0f, 19.0f, 13.0f, 1.5f), S("M8 20.5h8M10 8.6a3.2 3.2 0 0 1 0 3.8M13 7a6 6 0 0 1 0 7")),
    "SETTINGS" to Ic(24.0f, 24.0f, 1.5f, true, S("M10.11 4.95 L10.65 2.39 A9.7 9.7 0 0 1 13.35 2.39 L13.89 4.95 A7.3 7.3 0 0 1 15.65 5.68 L17.84 4.25 A9.7 9.7 0 0 1 19.75 6.16 L18.32 8.35 A7.3 7.3 0 0 1 19.05 10.11 L21.61 10.65 A9.7 9.7 0 0 1 21.61 13.35 L19.05 13.89 A7.3 7.3 0 0 1 18.32 15.65 L19.75 17.84 A9.7 9.7 0 0 1 17.84 19.75 L15.65 18.32 A7.3 7.3 0 0 1 13.89 19.05 L13.35 21.61 A9.7 9.7 0 0 1 10.65 21.61 L10.11 19.05 A7.3 7.3 0 0 1 8.35 18.32 L6.16 19.75 A9.7 9.7 0 0 1 4.25 17.84 L5.68 15.65 A7.3 7.3 0 0 1 4.95 13.89 L2.39 13.35 A9.7 9.7 0 0 1 2.39 10.65 L4.95 10.11 A7.3 7.3 0 0 1 5.68 8.35 L4.25 6.16 A9.7 9.7 0 0 1 6.16 4.25 L8.35 5.68 A7.3 7.3 0 0 1 10.11 4.95Z"), SC(12.0f, 12.0f, 3.0f)),
    "EQ" to Ic(14.0f, 14.0f, 1.4f, false, S("M2 1v12M7 1v12M12 1v12"), W("M.5 9h3M5.5 4h3M10.5 7h3", 2.0f)),
    "FULL" to Ic(14.0f, 14.0f, 1.4f, false, S("M1 5V1h4M9 1h4v4M13 9v4H9M5 13H1V9")),
    "FULL_EXIT" to Ic(14.0f, 14.0f, 1.4f, false, S("M5 1v4H1M13 5H9V1M9 13V9h4M1 9h4v4")),
    "MARK" to Ic(376.0f, 234.0f, 16.0f, true, S("M108 92L108 8L162 92L162 8"), S("M268 50A37 42 0 1 1 194 50A37 42 0 1 1 268 50Z"), S("M8 142L8 226L50 226"), S("M156 184A37 42 0 1 1 82 184A37 42 0 1 1 156 184Z"), S("M248.8 151.8A37 42 0 1 0 261.9 187.7L232 187.7"), S("M368 184A37 42 0 1 1 294 184A37 42 0 1 1 368 184Z")),
    "WIN_MIN" to Ic(10.0f, 10.0f, 1.0f, false, S("M0 5.5h10")),
    "WIN_MAX" to Ic(10.0f, 10.0f, 1.0f, false, SR(0.5f, 0.5f, 9.0f, 9.0f, 0.0f)),
    "WIN_RESTORE" to Ic(10.0f, 10.0f, 1.0f, false, S("M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z")),
    "WIN_CLOSE" to Ic(10.0f, 10.0f, 1.0f, false, S("M.5.5l9 9M9.5.5l-9 9")),
    "PREV" to Ic(24.0f, 24.0f, 0.0f, true, F("M5 4h2.5v16H5zM20 4.8v14.4a1 1 0 0 1-1.5.86L8.6 13.3a1.5 1.5 0 0 1 0-2.6l9.9-6.76A1 1 0 0 1 20 4.8z")),
    "NEXT" to Ic(24.0f, 24.0f, 0.0f, true, F("M16.5 4H19v16h-2.5zM4 4.8v14.4a1 1 0 0 0 1.5.86l9.9-6.76a1.5 1.5 0 0 0 0-2.6L5.5 3.94A1 1 0 0 0 4 4.8z")),
    "BACK10" to Ic(24.0f, 24.0f, 1.5f, true, S("M5.2 9.2A7.6 7.6 0 1 1 4.4 13"), S("M4.2 4.6v4.9h4.9")),
    "FWD10" to Ic(24.0f, 24.0f, 1.5f, true, S("M18.8 9.2A7.6 7.6 0 1 0 19.6 13"), S("M19.8 4.6v4.9h-4.9")),
    "PLAY" to Ic(24.0f, 24.0f, 0.0f, true, F("M6 3.5v17a1 1 0 0 0 1.5.86l14-8.5a1 1 0 0 0 0-1.72l-14-8.5A1 1 0 0 0 6 3.5z")),
    "PAUSE" to Ic(24.0f, 24.0f, 0.0f, true, FR(4.0f, 3.0f, 6.0f, 18.0f, 0.0f), FR(14.0f, 3.0f, 6.0f, 18.0f, 0.0f)),
    "SHUFFLE" to Ic(24.0f, 24.0f, 1.9f, true, S("M3.5 7.5h3.2c1.5 0 2.9.8 3.7 2l2.9 4.5c.8 1.2 2.2 2 3.7 2h2.5M17.5 13l3 3-3 3M3.5 16h3.2c1.1 0 2.1-.4 2.8-1.1M14.4 9.1c.7-.7 1.7-1.1 2.8-1.1h2.3M17.5 5l3 3-3 3")),
    "REPEAT" to Ic(24.0f, 24.0f, 0.0f, true, F("M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4z")),
    "HEART" to Ic(24.0f, 24.0f, 2.0f, true, S("M12 20.5s-7.5-4.6-9.3-9.2C1.5 8.1 3.6 4.5 7.2 4.5c2.1 0 3.6 1.2 4.8 2.9 1.2-1.7 2.7-2.9 4.8-2.9 3.6 0 5.7 3.6 4.5 6.8-1.8 4.6-9.3 9.2-9.3 9.2z")),
    "HEART_ON" to Ic(24.0f, 24.0f, 2.0f, true, F("M12 20.5s-7.5-4.6-9.3-9.2C1.5 8.1 3.6 4.5 7.2 4.5c2.1 0 3.6 1.2 4.8 2.9 1.2-1.7 2.7-2.9 4.8-2.9 3.6 0 5.7 3.6 4.5 6.8-1.8 4.6-9.3 9.2-9.3 9.2z"), S("M12 20.5s-7.5-4.6-9.3-9.2C1.5 8.1 3.6 4.5 7.2 4.5c2.1 0 3.6 1.2 4.8 2.9 1.2-1.7 2.7-2.9 4.8-2.9 3.6 0 5.7 3.6 4.5 6.8-1.8 4.6-9.3 9.2-9.3 9.2z")),
    "SING" to Ic(24.0f, 24.0f, 0.0f, true, FR(9.0f, 3.0f, 6.0f, 11.0f, 3.0f), F("M5.5 11a6.5 6.5 0 0 0 13 0")),
    "SING_ON" to Ic(24.0f, 24.0f, 1.5f, true, FR(9.0f, 3.0f, 6.0f, 11.0f, 3.0f), F("M5.5 11a6.5 6.5 0 0 0 13 0"), SR(9.0f, 3.0f, 6.0f, 11.0f, 3.0f), S("M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21")),
    "QUEUE" to Ic(24.0f, 24.0f, 1.8f, true, S("M4 6h12M4 11h12M4 16h7"), S("M15.5 14v7l5.5-3.5z")),
    "HEADPHONES" to Ic(24.0f, 24.0f, 1.8f, true, S("M4.6 14.2v-2.4a7.4 7.4 0 0 1 14.8 0v2.4"), SR(3.2f, 13.4f, 4.2f, 6.8f, 1.9f), SR(16.6f, 13.4f, 4.2f, 6.8f, 1.9f)),
    "MORE" to Ic(24.0f, 24.0f, 0.0f, true, FC(5.0f, 12.0f, 2.0f), FC(12.0f, 12.0f, 2.0f), FC(19.0f, 12.0f, 2.0f)),
    "VOL_HIGH" to Ic(24.0f, 24.0f, 1.8f, true, F("M3.5 9.5h3.5l4.5-4.2v13.4L7 14.5H3.5z"), S("M15 9.2a4 4 0 0 1 0 5.6"), S("M17.6 6.6a7.6 7.6 0 0 1 0 10.8")),
    "VOL_LOW" to Ic(24.0f, 24.0f, 1.8f, true, F("M3.5 9.5h3.5l4.5-4.2v13.4L7 14.5H3.5z"), S("M15 9.2a4 4 0 0 1 0 5.6")),
    "VOL_MUTE" to Ic(24.0f, 24.0f, 1.8f, true, F("M3.5 9.5h3.5l4.5-4.2v13.4L7 14.5H3.5z"), S("M15.5 9.5l5 5M20.5 9.5l-5 5")),
    "X" to Ic(24.0f, 24.0f, 1.7f, true, S("M6 6l12 12M18 6L6 18")),
    "GRIP" to Ic(24.0f, 24.0f, 1.8f, true, S("M5 8h14M5 12h14M5 16h14")),
    "NOTE" to Ic(24.0f, 24.0f, 1.7f, true, S("M9 17.5V6.5l10-2v11"), SC(6.5f, 17.5f, 2.5f), SC(16.5f, 15.5f, 2.5f)),
    "LINE_HEART" to Ic(24.0f, 24.0f, 1.7f, true, S("M12 20.5s-7.5-4.6-9.3-9.2C1.5 8.1 3.6 4.5 7.2 4.5c2.1 0 3.6 1.2 4.8 2.9 1.2-1.7 2.7-2.9 4.8-2.9 3.6 0 5.7 3.6 4.5 6.8-1.8 4.6-9.3 9.2-9.3 9.2z")),
    "SHELF" to Ic(24.0f, 24.0f, 1.7f, true, S("M5 4v16M9.5 4v16M14 4v16M16.5 4.8l3.6 14.6")),
    "DOWN" to Ic(24.0f, 24.0f, 1.7f, true, S("M12 3.5v11M7 10l5 5 5-5M4.5 20h15")),
    "PLUS" to Ic(24.0f, 24.0f, 1.7f, true, S("M12 5v14M5 12h14")),
    "MINUS" to Ic(24.0f, 24.0f, 1.7f, true, S("M5 12h14")),
    "CHECK" to Ic(24.0f, 24.0f, 1.7f, true, S("M5 12.5l4.5 4.5L19 7.5")),
    "BACK" to Ic(24.0f, 24.0f, 1.7f, true, S("M14.5 5.5L8 12l6.5 6.5")),
    "CHART" to Ic(24.0f, 24.0f, 1.7f, true, S("M4.5 20V11M10 20V5M15.5 20v-7M21 20H3")),
    "IMPORT" to Ic(24.0f, 24.0f, 1.7f, true, S("M12 3.5v10M8 9.5l4 4 4-4"), S("M5 14.5v4a1.5 1.5 0 0 0 1.5 1.5h11a1.5 1.5 0 0 0 1.5-1.5v-4")),
    "MIC" to Ic(24.0f, 24.0f, 1.7f, true, SR(9.0f, 3.0f, 6.0f, 11.0f, 3.0f), S("M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21")),
    "SPEAKER" to Ic(24.0f, 24.0f, 1.7f, true, S("M4 9.5h3.5L12 5.5v13l-4.5-4H4z"), S("M15.5 9.5a3.5 3.5 0 0 1 0 5M18 7a7 7 0 0 1 0 10")),
    "RADIO" to Ic(24.0f, 24.0f, 1.7f, true, SC(12.0f, 12.0f, 1.8f), S("M8.2 8.2a5.4 5.4 0 0 0 0 7.6M15.8 8.2a5.4 5.4 0 0 1 0 7.6M5.2 5.2a9.6 9.6 0 0 0 0 13.6M18.8 5.2a9.6 9.6 0 0 1 0 13.6")),
    "MUTE" to Ic(24.0f, 24.0f, 1.7f, true, S("M4 9.5h3.5L12 5.5v13l-4.5-4H4z"), S("M16 9.5l5 5M21 9.5l-5 5")),
    "BOOK" to Ic(24.0f, 24.0f, 1.7f, true, S("M4 5.5c2.7-1.2 5.3-1.2 8 .5v13c-2.7-1.7-5.3-1.7-8-.5zM20 5.5c-2.7-1.2-5.3-1.2-8 .5v13c2.7-1.7 5.3-1.7 8-.5z")),
    "COMPASS" to Ic(24.0f, 24.0f, 1.7f, true, SC(12.0f, 12.0f, 8.5f), S("M15.5 8.5l-2 5-5 2 2-5z")),
    "GO" to Ic(24.0f, 24.0f, 0.0f, true, F("M8 5.5v13l10.5-6.5z")),
    "PLAY_NEXT" to Ic(24.0f, 24.0f, 1.7f, true, S("M5 5.5v13l9.5-6.5z"), S("M18.5 5.5v13")),
    "CAR" to Ic(24.0f, 24.0f, 1.7f, true, S("M4 16.5v-4l2-5.5h12l2 5.5v4M4 12.5h16M4 16.5h16M6.5 16.5v2M17.5 16.5v2"), SC(7.5f, 14.5f, 0.6f), SC(16.5f, 14.5f, 0.6f)),
    "QR" to Ic(24.0f, 24.0f, 1.7f, true, S("M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h2.5v2.5H14zM17.5 17.5H20V20h-2.5zM14 20h1M20 14v1")),
    "FIND" to Ic(24.0f, 24.0f, 1.7f, true, SC(10.5f, 10.5f, 6.0f), S("M15 15l5 5")),
) }
