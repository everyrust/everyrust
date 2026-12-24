package com.everyrust.ui

import android.content.pm.ActivityInfo
import androidx.annotation.OptIn
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.retain.RetainObserver
import androidx.compose.runtime.retain.retain
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.util.ExperimentalApi
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.compose.material3.Player
import androidx.media3.ui.compose.material3.PlayerDefaults
import androidx.media3.ui.compose.material3.buttons.MuteButton
import androidx.media3.ui.compose.material3.buttons.PlaybackSpeedToggleButton
import androidx.media3.ui.compose.material3.indicator.DurationText
import kotlinx.coroutines.delay

/** How long the buttons stay while the video plays. */
private const val CONTROLS_MILLIS = 3_000L

/** The Material 3 player of Media3. */
@Composable
internal fun VideoView(widget: Widget.Video, modifier: Modifier) {
    val context = LocalContext.current
    var position by rememberSaveable(widget.url) { mutableLongStateOf(0) }
    var isFull by rememberSaveable { mutableStateOf(false) }
    // The same player goes on when the phone is turned.
    val player =
        retain(widget.url) {
                RetainedPlayer(
                    ExoPlayer.Builder(context.applicationContext)
                        // Other apps are quiet while it plays, and it stops for a call.
                        .setAudioAttributes(sound, true)
                        // It also stops when the headphones are pulled out.
                        .setHandleAudioBecomingNoisy(true)
                        .build()
                        .apply {
                            setMediaItem(MediaItem.fromUri(widget.url), position)
                            prepare()
                        }
                )
            }
            .player
    LifecycleStartEffect(player) {
        onStopOrDispose {
            player.rewindIfEnded()
            position = player.currentPosition
            if (context.activity()?.isChangingConfigurations != true) player.pause()
        }
    }
    val shape =
        modifier
            .fillMaxWidth()
            .aspectRatio(widget.width.toFloat() / widget.height)
            .clip(RoundedCornerShape(8.dp))
    val setFull = { full: Boolean ->
        player.rewindIfEnded()
        isFull = full
    }
    // Light on dark, as the buttons are on top of the video.
    EveryrustTheme(LocalTheme.current, dark = true) {
        CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.onSurface) {
            if (isFull) {
                Box(shape.background(Color.Black))
                FullScreen(widget.width > widget.height, onClose = { setFull(false) }) {
                    VideoPlayer(player, widget.label, true, Modifier.fillMaxSize()) {
                        setFull(false)
                    }
                }
            } else {
                VideoPlayer(player, widget.label, false, shape) { setFull(true) }
            }
        }
    }
}

/** A video that ended doesn't draw its last picture on another surface, so it would be black. */
private fun Player.rewindIfEnded() {
    if (playbackState == Player.STATE_ENDED) {
        pause()
        seekTo(0)
    }
}

private val sound =
    AudioAttributes.Builder()
        .setUsage(C.USAGE_MEDIA)
        .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE)
        .build()

private class RetainedPlayer(val player: ExoPlayer) : RetainObserver {
    override fun onRetained() {}

    override fun onEnteredComposition() {}

    override fun onExitedComposition() {}

    override fun onRetired() = player.release()

    override fun onUnused() = player.release()
}

/** The whole screen, without the bars of the system. A wide video is shown sideways. */
@Composable
private fun FullScreen(isWide: Boolean, onClose: () -> Unit, content: @Composable () -> Unit) {
    val activity = LocalContext.current.activity()
    DisposableEffect(activity) {
        val before = activity?.requestedOrientation
        if (isWide) {
            activity?.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        }
        onDispose {
            // While it is turned, the next activity asks for the same again.
            if (before != null && !activity.isChangingConfigurations) {
                activity.requestedOrientation =
                    before.takeUnless { it == ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE }
                        ?: ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
        }
    }
    Dialog(
        onClose,
        DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        val view = LocalView.current
        LaunchedEffect(view) {
            val window = (view.parent as? DialogWindowProvider)?.window ?: return@LaunchedEffect
            WindowCompat.getInsetsController(window, view).run {
                systemBarsBehavior =
                    WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                hide(WindowInsetsCompat.Type.systemBars())
            }
        }
        Box(Modifier.fillMaxSize().background(Color.Black)) { content() }
    }
}

@OptIn(UnstableApi::class)
@kotlin.OptIn(ExperimentalApi::class)
@Composable
private fun VideoPlayer(
    player: ExoPlayer,
    label: String,
    isFull: Boolean,
    modifier: Modifier,
    onFullPressed: () -> Unit,
) {
    var showControls by remember { mutableStateOf(true) }
    var isPlaying by remember(player) { mutableStateOf(player.isPlaying) }
    var isLoading by remember(player) { mutableStateOf(false) }
    // Each press starts the time again.
    var presses by remember { mutableIntStateOf(0) }
    DisposableEffect(player) {
        val listener =
            object : Player.Listener {
                override fun onEvents(player: Player, events: Player.Events) {
                    isPlaying = player.isPlaying
                    isLoading =
                        player.playWhenReady && player.playbackState == Player.STATE_BUFFERING
                    if (player.playbackState == Player.STATE_ENDED) showControls = true
                    if (events.contains(Player.EVENT_POSITION_DISCONTINUITY)) presses++
                }
            }
        player.addListener(listener)
        onDispose { player.removeListener(listener) }
    }
    LaunchedEffect(showControls, isPlaying, presses) {
        if (showControls && isPlaying) {
            delay(CONTROLS_MILLIS)
            showControls = false
        }
    }
    val edges = if (isFull) Modifier.safeDrawingPadding() else Modifier
    Player(
        player,
        modifier
            .semantics { contentDescription = label }
            .clickable(
                interactionSource = null,
                indication = null,
                onClickLabel = stringResource(R.string.everyrust_video_controls),
            ) {
                showControls = !showControls
            },
        showControls = showControls,
        topControls = { it, visible ->
            PlayerDefaults.TopControls(it, visible, Modifier.fillMaxWidth().then(edges)) { player ->
                // The same background as Media3 gives the buttons in the middle.
                val button =
                    Modifier.background(
                        MaterialTheme.colorScheme.secondaryContainer.copy(alpha = 0.8f),
                        ButtonDefaults.shape,
                    )
                Row(
                    Modifier.align(Alignment.CenterEnd).padding(8.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    PlaybackSpeedToggleButton(
                        player,
                        button,
                        ButtonDefaults.textButtonColors(contentColor = LocalContentColor.current),
                    )
                    MuteButton(player, button)
                }
            }
        },
        centerControls = { it, visible ->
            if (isLoading) {
                CircularProgressIndicator(Modifier.align(Alignment.Center))
            } else {
                // There is no list of videos, so no previous and next one.
                PlayerDefaults.CenterControls(
                    it,
                    visible,
                    Modifier.fillMaxWidth(),
                    backSecondary = {},
                    forwardSecondary = {},
                )
            }
        },
        bottomControls = { it, visible ->
            PlayerDefaults.BottomControls(
                it,
                visible,
                edges,
                right = { player ->
                    DurationText(player, Modifier.padding(start = 8.dp))
                    IconButton(onFullPressed) {
                        Icon(
                            painterResource(
                                if (isFull) R.drawable.everyrust_fullscreen_exit
                                else R.drawable.everyrust_fullscreen
                            ),
                            stringResource(
                                if (isFull) R.string.everyrust_fullscreen_exit
                                else R.string.everyrust_fullscreen
                            ),
                        )
                    }
                },
            )
        },
    )
}
