@file:OptIn(ExperimentalSerializationApi::class)

package com.everyrust.ui

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonClassDiscriminator

// The Kotlin side of the types in `everyrust_ui`: `Widget`, `Patch` and `UiEvent`.

internal val json = Json

@Serializable
internal sealed interface Widget {
    @Serializable
    @SerialName("text")
    data class Text(val value: String, val style: TextStyle) : Widget

    @Serializable
    @SerialName("button")
    data class Button(val label: String, val icon: IconName?, val style: ButtonStyle) : Widget

    @Serializable
    @SerialName("textField")
    data class TextField(val label: String, val value: String, val multiline: Boolean) : Widget

    @Serializable
    @SerialName("icon")
    data class Icon(val name: IconName, val label: String) : Widget

    @Serializable @SerialName("row") data object Row : Widget

    @Serializable @SerialName("column") data object Column : Widget

    @Serializable @SerialName("list") data class List(val deletable: Boolean) : Widget

    @Serializable @SerialName("tabs") data class Tabs(val selected: Int) : Widget

    @Serializable
    @SerialName("tab")
    data class Tab(val title: String, val icon: IconName) : Widget

    @Serializable @SerialName("navigation") data object Navigation : Widget

    @Serializable @SerialName("screen") data class Screen(val title: String) : Widget

    @Serializable @SerialName("toolbar") data object Toolbar : Widget
}

@Serializable
internal enum class TextStyle {
    @SerialName("title") Title,
    @SerialName("headline") Headline,
    @SerialName("body") Body,
    @SerialName("caption") Caption,
}

@Serializable
internal enum class ButtonStyle {
    @SerialName("standard") Standard,
    @SerialName("primary") Primary,
    @SerialName("destructive") Destructive,
}

@Serializable
internal enum class IconName {
    @SerialName("add") Add,
    @SerialName("delete") Delete,
    @SerialName("edit") Edit,
    @SerialName("list") List,
    @SerialName("note") Note,
    @SerialName("search") Search,
    @SerialName("settings") Settings,
}

@Serializable
internal class WireNode(val id: Long, val widget: Widget, val children: List<WireNode>)

@Serializable
@JsonClassDiscriminator("op")
internal sealed interface Patch {
    @Serializable @SerialName("root") class Root(val node: WireNode) : Patch

    @Serializable @SerialName("update") class Update(val id: Long, val widget: Widget) : Patch

    @Serializable
    @SerialName("insert")
    class Insert(val parent: Long, val before: Long?, val node: WireNode) : Patch

    @Serializable
    @SerialName("move")
    class Move(val parent: Long, val id: Long, val before: Long?) : Patch

    @Serializable @SerialName("remove") class Remove(val parent: Long, val id: Long) : Patch
}

@Serializable internal class Reply(val patches: List<Patch>, val error: String?)

@Serializable internal data class UiEvent(val node: Long, val action: Action)

@Serializable
internal sealed interface Action {
    @Serializable @SerialName("press") data object Press : Action

    @Serializable @SerialName("change") data class Change(val text: String) : Action

    @Serializable @SerialName("select") data class Select(val index: Int) : Action

    @Serializable @SerialName("back") data class Back(val depth: Int) : Action

    @Serializable @SerialName("delete") data class Delete(val row: Long) : Action
}
