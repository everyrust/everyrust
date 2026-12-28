package com.everyrust.sound

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.annotation.OptIn
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.retain.RetainObserver
import androidx.compose.runtime.retain.retain
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.util.UnstableApi
import androidx.media3.common.util.Util
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.compose.material3.MiniController
import androidx.media3.ui.compose.material3.buttons.PlayPauseButton

private val media = AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).build()

/**
 * The Material 3 player of Media3 for sound: a card with the title, the button to play, and how far
 * it is.
 */
@OptIn(UnstableApi::class)
@Composable
internal fun SoundPlayerView(sound: SoundPlayer, modifier: Modifier) {
    val context = LocalContext.current
    // The same player goes on when the phone is turned.
    val player =
        retain(sound.url, sound.title) {
                val item =
                    MediaItem.Builder()
                        .setUri(sound.url)
                        .setMediaMetadata(MediaMetadata.Builder().setTitle(sound.title).build())
                        .build()
                RetainedPlayer(
                    ExoPlayer.Builder(context.applicationContext)
                        // Other apps are quiet while it plays, and it stops for a call.
                        .setAudioAttributes(media, true)
                        // It also stops when the headphones are pulled out.
                        .setHandleAudioBecomingNoisy(true)
                        .build()
                        .apply {
                            setMediaItem(item)
                            prepare()
                        }
                )
            }
            .player
    LifecycleStartEffect(player) {
        onStopOrDispose {
            if (context.activity()?.isChangingConfigurations != true) player.pause()
        }
    }
    MiniController(
        player,
        modifier.fillMaxWidth(),
        // A tap on the card plays or pauses, as there is no larger player to open.
        onClick = { Util.handlePlayPauseButtonAction(player) },
        // One sound, so no previous and next one.
        playerControls = { PlayPauseButton(it) },
    )
}

private class RetainedPlayer(val player: ExoPlayer) : RetainObserver {
    override fun onRetained() {}

    override fun onEnteredComposition() {}

    override fun onExitedComposition() {}

    override fun onRetired() = player.release()

    override fun onUnused() = player.release()
}

private tailrec fun Context.activity(): Activity? =
    when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.activity()
        else -> null
    }
