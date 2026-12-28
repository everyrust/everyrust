@file:OptIn(ExperimentalSerializationApi::class)

package com.everyrust.ui

import java.time.LocalDate
import java.time.LocalTime
import java.util.Base64
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonClassDiscriminator
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonEncoder
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long

// The Kotlin side of the types in `everyrust_ui`: `Widget`, `Patch`, `UiEvent` and the
// effects.

internal val json = Json

/** A day such as `2026-12-24`, which is also how `java.time` writes it. */
internal object DaySerializer : KSerializer<LocalDate> {
    override val descriptor = PrimitiveSerialDescriptor("Day", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: LocalDate) =
        encoder.encodeString(value.toString())

    override fun deserialize(decoder: Decoder): LocalDate = LocalDate.parse(decoder.decodeString())
}

/** A time such as `14:30`, without seconds. */
internal object MinuteSerializer : KSerializer<LocalTime> {
    override val descriptor = PrimitiveSerialDescriptor("Minute", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: LocalTime) =
        encoder.encodeString(value.toString())

    override fun deserialize(decoder: Decoder): LocalTime = LocalTime.parse(decoder.decodeString())
}

internal typealias Day = @Serializable(DaySerializer::class) LocalDate

internal typealias Minute = @Serializable(MinuteSerializer::class) LocalTime

@Serializable
internal sealed interface Widget {
    /** The input is JSON for the [com.everyrust.ui.Plugin] that draws it. */
    @Serializable
    @SerialName("plugin")
    data class Plugin(val name: String, val input: String) : Widget

    @Serializable
    @SerialName("text")
    data class Text(val value: String, val style: TextStyle) : Widget

    @Serializable
    @SerialName("dateText")
    data class DateText(val value: Day, val style: TextStyle) : Widget

    @Serializable
    @SerialName("timeText")
    data class TimeText(val value: Minute, val style: TextStyle) : Widget

    @Serializable
    @SerialName("button")
    data class Button(
        val label: String,
        val icon: IconName?,
        val style: ButtonStyle,
        val disabled: Boolean,
    ) : Widget

    @Serializable
    @SerialName("textField")
    data class TextField(
        val label: String,
        val value: String,
        val multiline: Boolean,
        val kind: FieldKind,
        val error: String?,
        /** Null if the field never suggests anything. */
        val suggestions: kotlin.collections.List<String>?,
    ) : Widget

    @Serializable
    @SerialName("icon")
    data class Icon(val name: IconName, val label: String) : Widget

    @Serializable @SerialName("row") data class Row(val gap: Gap, val align: Align) : Widget

    @Serializable
    @SerialName("column")
    data class Column(val gap: Gap, val align: Align) : Widget

    @Serializable
    @SerialName("list")
    data class List(
        val deletable: Boolean,
        val actions: kotlin.collections.List<RowAction>,
    ) : Widget

    @Serializable @SerialName("tabs") data class Tabs(val selected: Int) : Widget

    @Serializable
    @SerialName("tab")
    data class Tab(val title: String, val icon: IconName, val badge: Int) : Widget

    @Serializable @SerialName("navigation") data object Navigation : Widget

    @Serializable @SerialName("screen") data class Screen(val title: String) : Widget

    @Serializable @SerialName("toolbar") data object Toolbar : Widget

    @Serializable
    @SerialName("search")
    data class Search(val label: String, val value: String) : Widget

    @Serializable
    @SerialName("image")
    data class Image(val source: String, val label: String, val size: ImageSize) : Widget

    @Serializable
    @SerialName("video")
    data class Video(val url: String, val label: String, val width: Int, val height: Int) : Widget

    @Serializable
    @SerialName("toggle")
    data class Toggle(val label: String, val on: Boolean) : Widget

    @Serializable
    @SerialName("checkbox")
    data class Checkbox(val label: String, val on: Boolean) : Widget

    @Serializable
    @SerialName("stepper")
    data class Stepper(
        val label: String,
        val value: Int,
        val min: Int,
        val max: Int,
        /** The label is only for assistive technology. */
        val compact: Boolean,
    ) : Widget

    @Serializable
    @SerialName("datePicker")
    data class DatePicker(
        val label: String,
        val value: Day?,
        /** The first day that the user can choose. */
        val min: Day?,
        /** The last one. */
        val max: Day?,
        val error: String?,
    ) : Widget

    @Serializable
    @SerialName("dateRangePicker")
    data class DateRangePicker(
        val label: String,
        /** What the two days are called. Not used, because Material's calendar has its own words. */
        val names: kotlin.collections.List<String>,
        val value: Days?,
        /** The first day that the user can choose. */
        val min: Day?,
        /** The last one. */
        val max: Day?,
        val error: String?,
    ) : Widget

    @Serializable
    @SerialName("timePicker")
    data class TimePicker(val label: String, val value: Minute?, val error: String?) : Widget

    @Serializable
    @SerialName("select")
    data class Select(
        val label: String,
        val options: kotlin.collections.List<String>,
        val selected: Int?,
        val error: String?,
    ) : Widget

    @Serializable
    @SerialName("multiSelect")
    data class MultiSelect(
        val label: String,
        val options: kotlin.collections.List<String>,
        /** In the order of the options. */
        val selected: kotlin.collections.List<Int>,
        val error: String?,
    ) : Widget

    @Serializable @SerialName("card") data class Card(val press: String?) : Widget

    @Serializable @SerialName("accordion") data object Accordion : Widget

    @Serializable
    @SerialName("section")
    data class Section(val title: String, val open: Boolean) : Widget

    @Serializable @SerialName("grid") data class Grid(val columns: Int, val gap: Gap) : Widget

    @Serializable @SerialName("cell") data class Cell(val columns: Int) : Widget

    /** Its child comes, goes and changes with an animation. It has none while nothing is shown. */
    @Serializable
    @SerialName("animated")
    data class Animated(val transition: Transition) : Widget

    @Serializable @SerialName("sheet") data object Sheet : Widget

    @Serializable
    @SerialName("alert")
    data class Alert(val title: String, val message: String, val close: String) : Widget
}

@Serializable internal data class Days(val first: Day, val last: Day)

/** A button for each row of a list. */
@Serializable internal data class RowAction(val label: String, val icon: IconName)

@Serializable
internal sealed interface ImageSize {
    @Serializable @SerialName("small") data object Small : ImageSize

    @Serializable @SerialName("medium") data object Medium : ImageSize

    @Serializable
    @SerialName("wide")
    data class Wide(val width: Int, val height: Int) : ImageSize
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
internal enum class FieldKind {
    @SerialName("text") Text,
    @SerialName("name") Name,
    @SerialName("email") Email,
    @SerialName("phone") Phone,
    @SerialName("address") Address,
    @SerialName("number") Number,
}

@Serializable
internal enum class Transition {
    @SerialName("fade") Fade,
    @SerialName("slide") Slide,
    @SerialName("scale") Scale,
}

@Serializable
internal enum class Gap {
    @SerialName("none") None,
    @SerialName("small") Small,
    @SerialName("standard") Standard,
    @SerialName("large") Large,
}

@Serializable
internal enum class Align {
    @SerialName("start") Start,
    @SerialName("center") Center,
    @SerialName("end") End,
}

@Serializable
internal enum class IconName {
    @SerialName("add") Add,
    @SerialName("cart") Cart,
    @SerialName("collapse") Collapse,
    @SerialName("delete") Delete,
    @SerialName("edit") Edit,
    @SerialName("expand") Expand,
    @SerialName("filter") Filter,
    @SerialName("list") List,
    @SerialName("note") Note,
    @SerialName("search") Search,
    @SerialName("settings") Settings,
    @SerialName("star") Star,
}

@Serializable
internal class WireNode(
    val id: Long,
    val widget: Widget,
    val fill: Boolean,
    val children: List<WireNode>,
)

@Serializable
@JsonClassDiscriminator("op")
internal sealed interface Patch {
    @Serializable @SerialName("root") class Root(val node: WireNode) : Patch

    @Serializable
    @SerialName("update")
    class Update(val id: Long, val widget: Widget, val fill: Boolean) : Patch

    @Serializable
    @SerialName("insert")
    class Insert(val parent: Long, val before: Long?, val node: WireNode) : Patch

    @Serializable
    @SerialName("move")
    class Move(val parent: Long, val id: Long, val before: Long?) : Patch

    @Serializable @SerialName("remove") class Remove(val parent: Long, val id: Long) : Patch
}

/** Bytes are a base64 string in JSON. */
internal object Base64Serializer : KSerializer<ByteArray> {
    override val descriptor = PrimitiveSerialDescriptor("Base64", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: ByteArray) =
        encoder.encodeString(Base64.getEncoder().encodeToString(value))

    override fun deserialize(decoder: Decoder): ByteArray =
        Base64.getDecoder().decode(decoder.decodeString())
}

internal typealias Bytes = @Serializable(Base64Serializer::class) ByteArray

/** Work that the Rust app asks for. */
@Serializable
internal sealed interface Effect {
    @Serializable
    @SerialName("http")
    class Http(
        val method: String,
        val url: String,
        val headers: List<HttpHeader>,
        val body: Bytes,
    ) : Effect

    /** The result is the value. */
    @Serializable @SerialName("storageRead") class StorageRead(val key: String) : Effect

    /** The result is the previous value. */
    @Serializable
    @SerialName("storageWrite")
    class StorageWrite(val key: String, val value: Bytes) : Effect

    /** The result is the previous value. */
    @Serializable @SerialName("storageDelete") class StorageDelete(val key: String) : Effect

    /** The result is all keys, in any order. */
    @Serializable @SerialName("storageKeys") data object StorageKeys : Effect

    /** The result is the value. */
    @Serializable @SerialName("secureRead") class SecureRead(val key: String) : Effect

    /** The result is no value. */
    @Serializable
    @SerialName("secureWrite")
    class SecureWrite(val key: String, val value: Bytes) : Effect

    /** The result is no value. */
    @Serializable @SerialName("secureDelete") class SecureDelete(val key: String) : Effect

    /** Do the new migrations, and then all statements or none. The result is what each gave. */
    @Serializable
    @SerialName("database")
    class Database(
        val name: String,
        val migrations: List<String>,
        val statements: List<SqlStatement>,
    ) : Effect

    /** The result is the date and time where the user is. */
    @Serializable @SerialName("now") data object Now : Effect

    /**
     * A short text that goes away, with the label of its button. The result is whether the user
     * pressed that. The [Engine] shows it itself, and does not ask its [EffectRunner].
     */
    @Serializable
    @SerialName("message")
    class Message(val text: String, val action: String?) : Effect

    /**
     * Work of a [com.everyrust.ui.Plugin]. The input and the result are JSON. The [Engine] runs
     * it itself too.
     */
    @Serializable @SerialName("plugin") class Plugin(val name: String, val input: String) : Effect
}

/** The [params] are the values for the `?` in the SQL. */
@Serializable internal data class SqlStatement(val sql: String, val params: List<SqlValue>)

/** What a statement gave, and the number of rows that it inserted, updated or deleted. */
@Serializable
internal data class SqlRows(
    val columns: List<String>,
    val rows: List<List<SqlValue>>,
    val changed: Long,
)

/** What a column of a database can hold. */
@Serializable(SqlValueSerializer::class)
internal sealed interface SqlValue {
    data object Null : SqlValue

    data class Integer(val value: Long) : SqlValue

    data class Real(val value: Double) : SqlValue

    data class Text(val value: String) : SqlValue

    class Blob(val value: ByteArray) : SqlValue {
        override fun equals(other: Any?) = other is Blob && value.contentEquals(other.value)

        override fun hashCode() = value.contentHashCode()
    }
}

/** `"null"`, or an object with the type as its only key. */
internal object SqlValueSerializer : KSerializer<SqlValue> {
    override val descriptor = JsonElement.serializer().descriptor

    override fun serialize(encoder: Encoder, value: SqlValue) {
        val element =
            when (value) {
                SqlValue.Null -> JsonPrimitive("null")
                is SqlValue.Integer -> JsonObject(mapOf("integer" to JsonPrimitive(value.value)))
                is SqlValue.Real -> JsonObject(mapOf("real" to JsonPrimitive(value.value)))
                is SqlValue.Text -> JsonObject(mapOf("text" to JsonPrimitive(value.value)))
                is SqlValue.Blob -> {
                    val base64 = Base64.getEncoder().encodeToString(value.value)
                    JsonObject(mapOf("blob" to JsonPrimitive(base64)))
                }
            }
        (encoder as JsonEncoder).encodeJsonElement(element)
    }

    override fun deserialize(decoder: Decoder): SqlValue {
        val element = (decoder as JsonDecoder).decodeJsonElement()
        if (element == JsonPrimitive("null")) return SqlValue.Null
        val (type, value) =
            (element as? JsonObject)?.entries?.singleOrNull()
                ?: throw SerializationException("unknown value")
        return when (type) {
            "integer" -> SqlValue.Integer(value.jsonPrimitive.long)
            "real" -> SqlValue.Real(value.jsonPrimitive.double)
            "text" -> SqlValue.Text(value.jsonPrimitive.content)
            "blob" -> SqlValue.Blob(Base64.getDecoder().decode(value.jsonPrimitive.content))
            else -> throw SerializationException("unknown value")
        }
    }
}

@Serializable internal data class HttpHeader(val name: String, val value: String)

@Serializable
internal sealed interface EffectResult {
    /** The server answered, with any status code. */
    @Serializable
    @SerialName("response")
    class Response(val status: Int, val headers: List<HttpHeader>, val body: Bytes) : EffectResult

    @Serializable @SerialName("value") class Value(val value: Bytes?) : EffectResult

    @Serializable @SerialName("keys") class Keys(val keys: List<String>) : EffectResult

    @Serializable @SerialName("rows") class Rows(val results: List<SqlRows>) : EffectResult

    @Serializable @SerialName("now") class Now(val date: Day, val time: Minute) : EffectResult

    @Serializable @SerialName("message") class Message(val pressed: Boolean) : EffectResult

    @Serializable @SerialName("plugin") class Plugin(val output: String) : EffectResult

    @Serializable
    @SerialName("failed")
    class Failed(val reason: FailureReason, val message: String) : EffectResult
}

@Serializable
internal enum class FailureReason {
    @SerialName("io") Io,
    @SerialName("timeout") Timeout,
    @SerialName("url") Url,
    @SerialName("constraint") Constraint,
    @SerialName("unavailable") Unavailable,
    @SerialName("denied") Denied,
}

@Serializable internal class EffectRequest(val id: Long, val effect: Effect)

@Serializable internal class EffectResponse(val id: Long, val result: EffectResult)

@Serializable
internal class Reply(
    val patches: List<Patch>,
    val effects: List<EffectRequest>,
    val error: String?,
    val theme: Theme? = null,
)

/** The look that the app wants. Rust chose colors that can be read. */
@Serializable internal data class Theme(val accent: Accent?, val buttons: Corners)

/** Each color is the number `0xRRGGBB`. */
@Serializable
internal data class Accent(
    /** Behind the label of a primary button. */
    val fill: Int,
    val onFill: Int,
    /** Text in light mode. */
    val light: Int,
    /** Text in dark mode. */
    val dark: Int,
)

@Serializable
internal enum class Corners {
    @SerialName("platform") Platform,
    @SerialName("square") Square,
    @SerialName("rounded") Rounded,
    @SerialName("round") Round,
}

@Serializable internal data class UiEvent(val node: Long, val action: Action)

@Serializable
internal sealed interface Action {
    @Serializable @SerialName("press") data object Press : Action

    @Serializable @SerialName("change") data class Change(val text: String) : Action

    @Serializable @SerialName("select") data class Select(val index: Int) : Action

    @Serializable @SerialName("back") data class Back(val depth: Int) : Action

    @Serializable @SerialName("delete") data class Delete(val row: Long) : Action

    @Serializable
    @SerialName("rowAction")
    data class RowAction(val row: Long, val index: Int) : Action

    @Serializable @SerialName("resize") data class Resize(val width: Int) : Action

    @Serializable @SerialName("toggle") data class Toggle(val on: Boolean) : Action

    @Serializable @SerialName("step") data class Step(val value: Int) : Action

    @Serializable @SerialName("pickDate") data class PickDate(val date: Day) : Action

    @Serializable
    @SerialName("pickDates")
    data class PickDates(val first: Day, val last: Day) : Action

    @Serializable @SerialName("pickTime") data class PickTime(val time: Minute) : Action

    @Serializable @SerialName("close") data object Close : Action

    @Serializable @SerialName("phase") data class Phase(val foreground: Boolean) : Action

    @Serializable @SerialName("online") data class Online(val online: Boolean) : Action

    @Serializable @SerialName("link") data class Link(val url: String) : Action

    @Serializable @SerialName("background") data class Background(val name: String) : Action

    @Serializable
    @SerialName("backgroundEnded")
    data class BackgroundEnded(val name: String) : Action

    @Serializable @SerialName("plugin") data class Plugin(val output: String) : Action
}
