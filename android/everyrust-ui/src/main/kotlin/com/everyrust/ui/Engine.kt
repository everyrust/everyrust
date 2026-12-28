package com.everyrust.ui

import android.util.Log
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot

/** A node on screen. Compose redraws only what reads the parts that changed. */
@Stable
internal class UiNode(val id: Long, widget: Widget, fill: Boolean, children: List<UiNode>) {
    var widget by mutableStateOf(widget)
    /** Take all the free width. */
    var fill by mutableStateOf(fill)
    var children by mutableStateOf(children)
}

/** A text that goes away by itself, with the label of its button. */
internal class ShortMessage(val id: Long, val text: String, val action: String?)

/** Holds the UI tree of a Rust app, and keeps it up to date. Use it on the main thread. */
@Stable
internal class Engine(
    private val transport: Transport,
    val plugins: PluginRegistry = PluginRegistry(emptyList(), null),
    private val effects: EffectRunner,
) {
    var root by mutableStateOf<UiNode?>(null)
        private set

    var theme by mutableStateOf<Theme?>(null)
        private set

    /** The short message that the user sees now. */
    var message by mutableStateOf<ShortMessage?>(null)
        private set

    /** Set if the app and the renderer don't understand each other. */
    var failure by mutableStateOf<String?>(null)
        private set

    private val nodes = HashMap<Long, UiNode>()

    init {
        receive(transport.start())
        plugins.onBackground = ::background
        plugins.onBackgroundEnded = { tell(Action.BackgroundEnded(it)) }
        transport.onReload {
            failure = null
            receive(it)
        }
    }

    fun send(node: UiNode, action: Action) {
        val event = json.encodeToString(UiEvent(node.id, action))
        receive(transport.dispatch(event.encodeToByteArray()))
    }

    /** Tell the app how wide its window is, in dp. */
    fun resize(width: Int) {
        root?.let { send(it, Action.Resize(width)) }
    }

    /** Tell the app that the user sees it, or no longer. */
    fun changePhase(foreground: Boolean) {
        root?.let { send(it, Action.Phase(foreground)) }
    }

    /** Tell the app that the device has a network, or no longer. */
    fun changeOnline(online: Boolean) {
        root?.let { send(it, Action.Online(online)) }
    }

    /** The user opened a link to the app. */
    fun open(url: String) {
        root?.let { send(it, Action.Link(url)) }
    }

    /**
     * The system gives the app time for its work with this name. Gives false if the app can't take
     * it, for example because its `export_app!` has no `background`.
     */
    fun background(name: String): Boolean = tell(Action.Background(name))

    /** Sends an event that the user did not cause. Gives false if the app rejected it. */
    private fun tell(action: Action): Boolean {
        val root = root ?: return false
        val event = json.encodeToString(UiEvent(root.id, action))
        return receive(transport.dispatch(event.encodeToByteArray()))
    }

    private fun resolve(id: Long, result: EffectResult) {
        val response = json.encodeToString(EffectResponse(id, result))
        receive(transport.resolve(response.encodeToByteArray()))
    }

    /** Gives false if the app rejected the event. */
    private fun receive(bytes: ByteArray): Boolean {
        try {
            val reply = json.decodeFromString<Reply>(bytes.decodeToString())
            // For example a tap on a row that is being removed.
            reply.error?.let { Log.w(TAG, "The app rejected an event: $it") }
            reply.theme?.let { theme = it }
            Snapshot.withMutableSnapshot { apply(reply.patches) }
            for (request in reply.effects) {
                val effect = request.effect
                when (effect) {
                    is Effect.Message ->
                        show(ShortMessage(request.id, effect.text, effect.action))
                    is Effect.Plugin ->
                        plugins.run(effect.name, effect.input) { resolve(request.id, it) }
                    else -> effects.run(effect) { resolve(request.id, it) }
                }
            }
            return reply.error == null
        } catch (e: IllegalArgumentException) {
            // A reply that can't be read, or a patch for an unknown node.
            Log.e(TAG, "The UI can't be updated", e)
            failure = e.message ?: e.toString()
            return false
        }
    }

    private fun show(new: ShortMessage) {
        message?.let { close(it, pressed = false) }
        message = new
    }

    /** The time of the message is over, or the user pressed its button. */
    fun close(old: ShortMessage, pressed: Boolean) {
        // A press can come while it goes away.
        if (message !== old) return
        message = null
        resolve(old.id, EffectResult.Message(pressed))
    }

    private fun node(id: Long) = requireNotNull(nodes[id]) { "unknown node $id" }

    private fun apply(patches: List<Patch>) {
        // Collect the changes to each list of children, so that a list is copied
        // and drawn once and not for each row.
        val edits = HashMap<Long, ChildrenEdit>()
        fun edit(parent: Long) = edits.getOrPut(parent) { ChildrenEdit(node(parent)) }

        for (patch in patches) {
            when (patch) {
                is Patch.Root -> {
                    nodes.clear()
                    edits.clear()
                    root = mount(patch.node)
                }
                is Patch.Update -> {
                    val node = node(patch.id)
                    node.widget = patch.widget
                    node.fill = patch.fill
                }
                is Patch.Insert -> edit(patch.parent).place(mount(patch.node), patch.before)
                is Patch.Move -> edit(patch.parent).move(node(patch.id), patch.before)
                is Patch.Remove -> {
                    val node = node(patch.id)
                    edit(patch.parent).remove(node)
                    forget(node)
                }
            }
        }
        edits.values.forEach { it.commit() }
    }

    private fun mount(wire: WireNode): UiNode =
        UiNode(wire.id, wire.widget, wire.fill, wire.children.map(::mount)).also {
            nodes[wire.id] = it
        }

    private fun forget(node: UiNode) {
        nodes.remove(node.id)
        node.children.forEach(::forget)
    }

    private companion object {
        const val TAG = "Everyrust"
    }
}

/** The new children of one node, while a reply is applied. */
private class ChildrenEdit(private val parent: UiNode) {
    private val children = ArrayList(parent.children)
    private val removed = HashSet<UiNode>()

    /**
     * Where the last child was placed. Rust places children from last to first, so the next
     * position is here or to the left.
     */
    private var cursor = children.size

    fun remove(node: UiNode) {
        removed += node
    }

    fun move(node: UiNode, before: Long?) {
        finishRemoving()
        require(children.remove(node)) { "node ${node.id} is not in ${parent.id}" }
        place(node, before)
    }

    fun place(node: UiNode, before: Long?) {
        finishRemoving()
        cursor = if (before == null) children.size else indexOf(before)
        children.add(cursor, node)
    }

    fun commit() {
        finishRemoving()
        parent.children = children
    }

    private fun indexOf(id: Long): Int {
        for (index in minOf(cursor, children.lastIndex) downTo 0) {
            if (children[index].id == id) return index
        }
        val index = children.indexOfFirst { it.id == id }
        require(index >= 0) { "node $id is not in ${parent.id}" }
        return index
    }

    private fun finishRemoving() {
        if (removed.isEmpty()) return
        children.removeAll(removed)
        removed.clear()
        cursor = children.size
    }
}
