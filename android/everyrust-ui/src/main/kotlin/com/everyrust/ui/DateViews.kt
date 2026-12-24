@file:OptIn(ExperimentalMaterial3Api::class)

package com.everyrust.ui

import android.text.format.DateFormat
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DateRange
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDefaults
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimeInput
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDialog
import androidx.compose.material3.TimePickerDialogDefaults
import androidx.compose.material3.TimePickerDisplayMode
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/** The day as the user writes it. */
@Composable
internal fun LocalDate.text(): String {
    val locale = LocalConfiguration.current.locales[0]
    return format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(locale))
}

/** The time as the user writes it, with 12 or 24 hours as in the settings of the device. */
@Composable
internal fun LocalTime.text(): String {
    val locale = LocalConfiguration.current.locales[0]
    val hours = if (DateFormat.is24HourFormat(LocalContext.current)) "Hm" else "hm"
    val pattern = DateFormat.getBestDateTimePattern(locale, hours)
    return format(DateTimeFormatter.ofPattern(pattern, locale))
}

@Composable
internal fun DatePickerView(node: UiNode, widget: Widget.DatePicker, modifier: Modifier) {
    val engine = LocalEngine.current
    PickerField(widget.label, widget.value?.text(), widget.error, Icons.Default.DateRange, modifier) {
        close ->
        DateDialog(widget, close) { date ->
            // Rust assumes that the field shows this until it says otherwise.
            node.widget = widget.copy(value = date)
            engine.send(node, Action.PickDate(date))
        }
    }
}

@Composable
internal fun TimePickerView(node: UiNode, widget: Widget.TimePicker, modifier: Modifier) {
    val engine = LocalEngine.current
    val clock = ImageVector.vectorResource(R.drawable.everyrust_clock)
    PickerField(widget.label, widget.value?.text(), widget.error, clock, modifier) { close ->
        TimeDialog(widget, close) { time ->
            // Rust assumes that the field shows this until it says otherwise.
            node.widget = widget.copy(value = time)
            engine.send(node, Action.PickTime(time))
        }
    }
}

/** Material's field for a picker in a dialog. The dialog gets a function that closes it. */
@Composable
private fun PickerField(
    label: String,
    value: String?,
    error: String?,
    icon: ImageVector,
    modifier: Modifier,
    dialog: @Composable (close: () -> Unit) -> Unit,
) {
    var isOpen by remember { mutableStateOf(false) }
    val interactions = remember { MutableInteractionSource() }
    LaunchedEffect(interactions) {
        interactions.interactions.collect { if (it is PressInteraction.Release) isOpen = true }
    }
    OutlinedTextField(
        value = value.orEmpty(),
        onValueChange = {},
        modifier = modifier.fillMaxWidth().semantics { error?.let { error(it) } },
        readOnly = true,
        label = { Text(label) },
        trailingIcon = {
            IconButton({ isOpen = true }) {
                Icon(icon, stringResource(R.string.everyrust_choose, label))
            }
        },
        supportingText = error?.let { { Text(it) } },
        isError = error != null,
        singleLine = true,
        interactionSource = interactions,
    )
    if (isOpen) dialog { isOpen = false }
}

@Composable
private fun DateDialog(widget: Widget.DatePicker, close: () -> Unit, choose: (LocalDate) -> Unit) {
    val years = widget.years
    // The picker refuses to start outside of its years.
    val shown =
        (widget.value ?: LocalDate.now())
            .coerceIn(
                widget.min ?: LocalDate.of(years.first, 1, 1),
                widget.max ?: LocalDate.of(years.last, 12, 31),
            )
    val state =
        rememberDatePickerState(
            initialSelectedDateMillis = widget.value?.takeIf { it in widget }?.millis,
            initialDisplayedMonthMillis = shown.millis,
            yearRange = years,
            selectableDates =
                remember(widget.min, widget.max) {
                    object : SelectableDates {
                        override fun isSelectableDate(utcTimeMillis: Long) =
                            utcTimeMillis.date in widget

                        override fun isSelectableYear(year: Int) = year in years
                    }
                },
        )
    val chosen = state.selectedDateMillis?.date?.takeIf { it in widget }
    DatePickerDialog(
        onDismissRequest = close,
        confirmButton = {
            TextButton(
                {
                    close()
                    chosen?.let(choose)
                },
                enabled = chosen != null,
            ) {
                Text(stringResource(android.R.string.ok))
            }
        },
        dismissButton = {
            TextButton(close) { Text(stringResource(android.R.string.cancel)) }
        },
    ) {
        DatePicker(state)
    }
}

@Composable
private fun TimeDialog(widget: Widget.TimePicker, close: () -> Unit, choose: (LocalTime) -> Unit) {
    val start = remember { widget.value ?: LocalTime.now() }
    val state = rememberTimePickerState(start.hour, start.minute)
    // The clock does not fit on a phone that is held sideways.
    val height = LocalConfiguration.current.screenHeightDp.dp
    val hasClock = height > TimePickerDialogDefaults.MinHeightForTimePicker
    var wanted by remember { mutableStateOf(TimePickerDisplayMode.Picker) }
    val mode = if (hasClock) wanted else TimePickerDisplayMode.Input
    TimePickerDialog(
        onDismissRequest = close,
        confirmButton = {
            TextButton({
                close()
                choose(LocalTime.of(state.hour, state.minute))
            }) {
                Text(stringResource(android.R.string.ok))
            }
        },
        title = { TimePickerDialogDefaults.Title(mode) },
        modeToggleButton = {
            if (hasClock) {
                TimePickerDialogDefaults.DisplayModeToggle(
                    onDisplayModeChange = {
                        wanted =
                            if (mode == TimePickerDisplayMode.Picker) TimePickerDisplayMode.Input
                            else TimePickerDisplayMode.Picker
                    },
                    displayMode = mode,
                )
            }
        },
        dismissButton = {
            TextButton(close) { Text(stringResource(android.R.string.cancel)) }
        },
    ) {
        if (mode == TimePickerDisplayMode.Picker) TimePicker(state) else TimeInput(state)
    }
}

/** The years to scroll through. */
private val Widget.DatePicker.years: IntRange
    get() {
        val usual = DatePickerDefaults.YearRange
        val first = min?.year ?: minOf(usual.first, max?.year ?: usual.first)
        val last = max?.year ?: maxOf(usual.last, first)
        return first..last
    }

/** Whether the user can choose the day. */
private operator fun Widget.DatePicker.contains(date: LocalDate) =
    (min == null || date >= min) && (max == null || date <= max) && date.year in years

// Material's date picker counts in UTC, wherever the user is.
private val LocalDate.millis
    get() = atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()

private val Long.date: LocalDate
    get() = Instant.ofEpochMilli(this).atZone(ZoneOffset.UTC).toLocalDate()
