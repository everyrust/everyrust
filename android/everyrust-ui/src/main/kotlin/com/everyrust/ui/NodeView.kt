@file:OptIn(ExperimentalMaterial3Api::class)

package com.everyrust.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.expandIn
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.shrinkOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.ShoppingCart
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Badge
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuAnchorType
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.FloatingActionButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LargeTopAppBar
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SearchBar
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffold
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.collapse
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.expand
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay
import coil3.compose.AsyncImage
import kotlinx.coroutines.launch

internal val LocalEngine = staticCompositionLocalOf<Engine> { error("no engine") }

/** What each screen shows its short messages with. */
internal val LocalMessages = staticCompositionLocalOf { SnackbarHostState() }

internal val LocalTheme = staticCompositionLocalOf<Theme?> { null }

/** Goes back to the previous screen, or null on the first one. */
private val LocalBack = compositionLocalOf<(() -> Unit)?> { null }

/** The text of a column is where its children are, also if it has several lines. */
private val LocalTextAlign = compositionLocalOf { TextAlign.Start }

private val Spacing = 8.dp

/** What Material uses for things that can't be used now. */
private const val DisabledAlpha = 0.38f
private val Margin = 16.dp

@Composable
internal fun NodeView(node: UiNode, place: Modifier = Modifier) {
    val modifier = if (node.fill) place.fillMaxWidth() else place
    when (val widget = node.widget) {
        is Widget.Text -> TextView(widget, modifier)
        is Widget.DateText -> TextView(Widget.Text(widget.value.text(), widget.style), modifier)
        is Widget.TimeText -> TextView(Widget.Text(widget.value.text(), widget.style), modifier)
        is Widget.Button -> ButtonView(node, widget, modifier)
        is Widget.TextField -> TextFieldView(node, widget, modifier)
        is Widget.Icon ->
            Icon(widget.name.vector(), widget.label.ifEmpty { null }, modifier)
        is Widget.Row ->
            Row(
                modifier,
                horizontalArrangement = Arrangement.spacedBy(widget.gap.size(12.dp)),
                verticalAlignment = widget.align.vertical,
            ) {
                val isBesideList = node.scrollsItself
                node.children.forEach { child ->
                    // Without a weight, it would take the space of those that follow.
                    val place = if (child.fill) Modifier.weight(1f) else Modifier
                    when {
                        !isBesideList || child.scrollsItself -> NodeView(child, place)
                        // What is next to a list scrolls on its own.
                        child.fill ->
                            key(child.id) {
                                val scroll = rememberScrollState()
                                NodeView(
                                    child,
                                    place.fillMaxHeight().verticalScroll(scroll).padding(Margin),
                                )
                            }
                        else -> NodeView(child, place.padding(Margin))
                    }
                }
            }
        is Widget.Column -> ColumnView(node, widget, modifier)
        is Widget.List -> ListView(node, widget, modifier)
        is Widget.Tabs -> TabsView(node, widget.selected, modifier)
        is Widget.Navigation -> NavigationView(node, modifier)
        is Widget.Screen -> ScreenView(node, widget.title, modifier)
        is Widget.Image -> ImageView(widget, modifier)
        is Widget.Video -> VideoView(widget, modifier)
        is Widget.Plugin -> {
            val engine = LocalEngine.current
            val send = { output: String -> engine.send(node, Action.Plugin(output)) }
            engine.plugins.Draw(widget.name, widget.input, send, modifier)
        }
        is Widget.Toggle -> ToggleView(node, widget, modifier)
        is Widget.Checkbox -> CheckboxView(node, widget, modifier)
        is Widget.Stepper -> StepperView(node, widget, modifier)
        is Widget.DatePicker -> DatePickerView(node, widget, modifier)
        is Widget.DateRangePicker -> DateRangePickerView(node, widget, modifier)
        is Widget.TimePicker -> TimePickerView(node, widget, modifier)
        is Widget.Select -> SelectView(node, widget, modifier)
        is Widget.MultiSelect -> MultiSelectView(node, widget, modifier)
        is Widget.Card -> CardView(node, widget, modifier)
        is Widget.Accordion -> AccordionView(node, modifier)
        is Widget.Section -> SectionView(node, widget, modifier)
        is Widget.Grid -> GridView(node, widget, modifier)
        is Widget.Animated -> AnimatedView(node, widget, modifier)
        // Their parents draw these.
        is Widget.Cell,
        is Widget.Search,
        is Widget.Sheet,
        is Widget.Alert,
        is Widget.Tab,
        is Widget.Toolbar -> node.children.forEach { NodeView(it, modifier) }
    }
}

@Composable
private fun TextView(widget: Widget.Text, modifier: Modifier) {
    val type = MaterialTheme.typography
    val align = LocalTextAlign.current
    when (widget.style) {
        TextStyle.Title ->
            Text(
                widget.value,
                modifier.semantics { heading() },
                textAlign = align,
                style = type.headlineMedium,
            )
        TextStyle.Headline ->
            Text(widget.value, modifier, textAlign = align, style = type.titleMedium)
        TextStyle.Body -> Text(widget.value, modifier, textAlign = align, style = type.bodyLarge)
        TextStyle.Caption ->
            Text(
                widget.value,
                modifier,
                textAlign = align,
                style = type.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
    }
}

@Composable
private fun ButtonView(node: UiNode, widget: Widget.Button, modifier: Modifier) {
    val engine = LocalEngine.current
    val press = { engine.send(node, Action.Press) }
    val enabled = !widget.disabled
    val theme = LocalTheme.current
    val shape = theme?.buttons?.shape ?: ButtonDefaults.shape
    val label: @Composable () -> Unit = {
        widget.icon?.let { Icon(it.vector(), null, Modifier.padding(end = Spacing)) }
        Text(widget.label)
    }
    when {
        node.children.isNotEmpty() ->
            Box(
                modifier
                    .clickable(enabled, widget.label, Role.Button, onClick = press)
                    .alpha(if (enabled) 1f else DisabledAlpha)
                    .padding(horizontal = Margin, vertical = 12.dp)
            ) {
                AlignText(Align.Start) { node.children.forEach { NodeView(it) } }
            }
        widget.style == ButtonStyle.Primary ->
            Button(press, modifier, enabled, shape, primaryColors(theme)) { label() }
        widget.style == ButtonStyle.Destructive ->
            TextButton(
                press,
                modifier,
                enabled,
                shape,
                colors =
                    ButtonDefaults.textButtonColors(
                        contentColor = MaterialTheme.colorScheme.error
                    ),
            ) {
                label()
            }
        else -> TextButton(press, modifier, enabled, shape) { label() }
    }
}

@Composable
private fun primaryColors(theme: Theme?): ButtonColors {
    if (theme?.accent == null) return ButtonDefaults.buttonColors()
    val colors = MaterialTheme.colorScheme
    return ButtonDefaults.buttonColors(colors.primaryContainer, colors.onPrimaryContainer)
}

/** Null if the platform decides. */
private val Corners.shape: Shape?
    get() =
        when (this) {
            Corners.Platform -> null
            Corners.Square -> RectangleShape
            Corners.Rounded -> RoundedCornerShape(8.dp)
            Corners.Round -> CircleShape
        }

@Composable
private fun TextFieldView(node: UiNode, widget: Widget.TextField, modifier: Modifier) {
    val suggestions = widget.suggestions
    if (suggestions == null) {
        val cursor = remember { mutableStateOf(TextFieldValue(widget.value)) }
        FieldView(node, widget, cursor, modifier)
        return
    }
    val engine = LocalEngine.current
    val cursor = remember { mutableStateOf(TextFieldValue(widget.value)) }
    var isOpen by remember { mutableStateOf(false) }
    val isShown = isOpen && suggestions.isNotEmpty()
    ExposedDropdownMenuBox(isShown, { isOpen = it }, modifier) {
        FieldView(
            node,
            widget,
            cursor,
            Modifier.menuAnchor(ExposedDropdownMenuAnchorType.PrimaryEditable).fillMaxWidth(),
        ) {
            isOpen = true
        }
        ExposedDropdownMenu(isShown, { isOpen = false }) {
            suggestions.forEachIndexed { index, option ->
                DropdownMenuItem(
                    text = { Text(option) },
                    onClick = {
                        isOpen = false
                        engine.send(node, Action.Select(index))
                        // Behind the text that the app has put there.
                        val text = (node.widget as? Widget.TextField)?.value.orEmpty()
                        cursor.value = TextFieldValue(text, TextRange(text.length))
                    },
                )
            }
        }
    }
}

/** `cursor` holds where the user is in the text. The text itself comes from the app. */
@Composable
private fun FieldView(
    node: UiNode,
    widget: Widget.TextField,
    cursor: MutableState<TextFieldValue>,
    modifier: Modifier,
    onTyped: () -> Unit = {},
) {
    val engine = LocalEngine.current
    OutlinedTextField(
        value = cursor.value.copy(text = widget.value),
        onValueChange = { new ->
            cursor.value = new
            if (new.text != widget.value) {
                onTyped()
                // Rust assumes that the field shows this until it says otherwise.
                node.widget = widget.copy(value = new.text)
                engine.send(node, Action.Change(new.text))
            }
        },
        modifier =
            modifier.semantics {
                widget.kind.content?.let { contentType = it }
                widget.error?.let { error(it) }
            },
        label = { Text(widget.label) },
        supportingText = widget.error?.let { { Text(it) } },
        isError = widget.error != null,
        keyboardOptions = widget.kind.keyboard,
        singleLine = !widget.multiline,
        minLines = if (widget.multiline) 3 else 1,
    )
}

private val FieldKind.keyboard: KeyboardOptions
    get() =
        when (this) {
            FieldKind.Text -> KeyboardOptions.Default
            FieldKind.Name ->
                KeyboardOptions(KeyboardCapitalization.Words, autoCorrectEnabled = false)
            FieldKind.Email ->
                KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Email)
            FieldKind.Phone -> KeyboardOptions(keyboardType = KeyboardType.Phone)
            FieldKind.Address -> KeyboardOptions(KeyboardCapitalization.Words)
            FieldKind.Number -> KeyboardOptions(keyboardType = KeyboardType.Decimal)
        }

/** What Android offers to fill in. */
private val FieldKind.content: ContentType?
    get() =
        when (this) {
            FieldKind.Text,
            FieldKind.Number -> null
            FieldKind.Name -> ContentType.PersonFullName
            FieldKind.Email -> ContentType.EmailAddress
            FieldKind.Phone -> ContentType.PhoneNumber
            FieldKind.Address -> ContentType.PostalAddress
        }

@Composable
private fun ToggleView(node: UiNode, widget: Widget.Toggle, modifier: Modifier) {
    val engine = LocalEngine.current
    // The label belongs to the switch, for touches and for screen readers.
    Row(
        modifier.heightIn(min = 48.dp).toggleable(widget.on, role = Role.Switch) { on ->
            // Rust assumes that the switch shows this until it says otherwise.
            node.widget = widget.copy(on = on)
            engine.send(node, Action.Toggle(on))
        },
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(widget.label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        Switch(widget.on, onCheckedChange = null)
    }
}

@Composable
private fun CheckboxView(node: UiNode, widget: Widget.Checkbox, modifier: Modifier) {
    val engine = LocalEngine.current
    Row(
        modifier.heightIn(min = 48.dp).toggleable(widget.on, role = Role.Checkbox) { on ->
            // Rust assumes that the box shows this until it says otherwise.
            node.widget = widget.copy(on = on)
            engine.send(node, Action.Toggle(on))
        },
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(widget.on, onCheckedChange = null)
        Text(widget.label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
    }
}

/** Material has no stepper, so this is made of its icon buttons. */
@Composable
private fun StepperView(node: UiNode, widget: Widget.Stepper, modifier: Modifier) {
    val engine = LocalEngine.current
    val change = { value: Int ->
        // Rust assumes that the control shows this until it says otherwise.
        node.widget = widget.copy(value = value)
        engine.send(node, Action.Step(value))
    }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        if (!widget.compact) {
            Text(widget.label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        }
        FilledTonalIconButton(
            { change((widget.value - 1).coerceIn(widget.min, widget.max)) },
            enabled = widget.value > widget.min,
        ) {
            Icon(
                ImageVector.vectorResource(R.drawable.everyrust_remove),
                stringResource(R.string.everyrust_less, widget.label),
            )
        }
        Text(
            widget.value.toString(),
            Modifier.widthIn(min = 40.dp).semantics {
                contentDescription = "${widget.label}: ${widget.value}"
                liveRegion = LiveRegionMode.Polite
            },
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.titleMedium,
        )
        FilledTonalIconButton(
            { change((widget.value + 1).coerceIn(widget.min, widget.max)) },
            enabled = widget.value < widget.max,
        ) {
            Icon(Icons.Default.Add, stringResource(R.string.everyrust_more, widget.label))
        }
    }
}

@Composable
private fun SelectView(node: UiNode, widget: Widget.Select, modifier: Modifier) {
    val engine = LocalEngine.current
    val chosen = widget.selected?.let(widget.options::getOrNull).orEmpty()
    MenuView(widget.label, chosen, widget.error, modifier) { close ->
        widget.options.forEachIndexed { index, option ->
            DropdownMenuItem(
                text = { Text(option) },
                onClick = {
                    close()
                    if (index != widget.selected) {
                        // Rust assumes that the menu shows this until it says otherwise.
                        node.widget = widget.copy(selected = index)
                        engine.send(node, Action.Select(index))
                    }
                },
            )
        }
    }
}

@Composable
private fun MultiSelectView(node: UiNode, widget: Widget.MultiSelect, modifier: Modifier) {
    val engine = LocalEngine.current
    val chosen = widget.selected.joinToString { widget.options[it] }
    // It stays open, to choose more than one.
    MenuView(widget.label, chosen, widget.error, modifier) {
        widget.options.forEachIndexed { index, option ->
            val isChosen = index in widget.selected
            DropdownMenuItem(
                text = { Text(option) },
                onClick = {
                    // Rust assumes that the menu shows this until it says otherwise.
                    val selected =
                        if (isChosen) widget.selected - index
                        else (widget.selected + index).sorted()
                    node.widget = widget.copy(selected = selected)
                    engine.send(node, Action.Select(index))
                },
                modifier =
                    Modifier.semantics {
                        role = Role.Checkbox
                        toggleableState = ToggleableState(isChosen)
                    },
                leadingIcon = { Checkbox(isChosen, onCheckedChange = null) },
            )
        }
    }
}

/** A field that opens a menu. The items get a function that closes it. */
@Composable
private fun MenuView(
    label: String,
    value: String,
    error: String?,
    modifier: Modifier,
    items: @Composable (close: () -> Unit) -> Unit,
) {
    var isOpen by remember { mutableStateOf(false) }
    ExposedDropdownMenuBox(isOpen, { isOpen = it }, modifier) {
        OutlinedTextField(
            value = value,
            onValueChange = {},
            modifier =
                Modifier.menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable)
                    .fillMaxWidth()
                    .semantics { error?.let { error(it) } },
            readOnly = true,
            label = { Text(label) },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(isOpen) },
            supportingText = error?.let { { Text(it) } },
            isError = error != null,
            singleLine = true,
        )
        ExposedDropdownMenu(isOpen, { isOpen = false }) { items { isOpen = false } }
    }
}

@Composable
private fun CardView(node: UiNode, widget: Widget.Card, modifier: Modifier) {
    val engine = LocalEngine.current
    val content: @Composable ColumnScope.() -> Unit = {
        Box(Modifier.padding(Margin)) {
            AlignText(Align.Start) { node.children.forEach { NodeView(it) } }
        }
    }
    if (widget.press == null) {
        Card(modifier, content = content)
    } else {
        Card(
            { engine.send(node, Action.Press) },
            modifier.semantics {
                contentDescription = widget.press
                role = Role.Button
            },
            content = content,
        )
    }
}

@Composable
private fun AccordionView(node: UiNode, modifier: Modifier) {
    Card(modifier) {
        node.children.forEachIndexed { index, section ->
            key(section.id) {
                if (index > 0) HorizontalDivider()
                NodeView(section)
            }
        }
    }
}

/** Material has no accordion. This is its list item, which shows more below it. */
@Composable
private fun SectionView(node: UiNode, widget: Widget.Section, modifier: Modifier) {
    val engine = LocalEngine.current
    val toggle = {
        // Rust assumes that the section is like this until it says otherwise.
        node.widget = widget.copy(open = !widget.open)
        engine.send(node, Action.Toggle(!widget.open))
    }
    val turn by animateFloatAsState(if (widget.open) 180f else 0f)
    Column(modifier) {
        ListItem(
            headlineContent = { Text(widget.title) },
            Modifier.clickable(onClick = toggle).semantics {
                // A screen reader says from these whether it is open.
                if (widget.open) {
                    collapse { toggle().let { true } }
                } else {
                    expand { toggle().let { true } }
                }
            },
            trailingContent = {
                Icon(Icons.Default.KeyboardArrowDown, null, Modifier.rotate(turn))
            },
            colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        )
        AnimatedVisibility(widget.open) {
            Box(Modifier.fillMaxWidth().padding(start = Margin, end = Margin, bottom = Margin)) {
                AlignText(Align.Start) { node.children.forEach { NodeView(it) } }
            }
        }
    }
}

/**
 * The child that leaves is still drawn while the new one comes, because the node is kept. While
 * nothing is shown, it is not in the layout, so the column has no gap for it. It moves with the
 * springs of Material 3. With animations turned off in the settings, it changes at once.
 */
@Composable
private fun AnimatedView(node: UiNode, widget: Widget.Animated, modifier: Modifier) {
    val motion = StandardMotion
    val child = node.children.firstOrNull()
    // What was shown last, while it leaves.
    val shown = remember { mutableStateOf(child) }
    if (child != null) shown.value = child
    val enter: EnterTransition
    val exit: ExitTransition
    when (widget.transition) {
        Transition.Fade -> {
            enter = fadeIn(motion.defaultEffectsSpec())
            exit = fadeOut(motion.defaultEffectsSpec())
        }
        Transition.Slide -> {
            enter = slideInVertically(motion.defaultSpatialSpec()) { it } +
                fadeIn(motion.defaultEffectsSpec())
            exit = slideOutVertically(motion.defaultSpatialSpec()) { -it } +
                fadeOut(motion.defaultEffectsSpec())
        }
        Transition.Scale -> {
            enter = scaleIn(motion.defaultSpatialSpec()) + fadeIn(motion.defaultEffectsSpec())
            exit = scaleOut(motion.defaultSpatialSpec()) + fadeOut(motion.defaultEffectsSpec())
        }
    }
    // The space opens and closes with the content.
    AnimatedVisibility(
        child != null,
        modifier,
        enter = enter + expandIn(motion.defaultSpatialSpec()),
        exit = exit + shrinkOut(motion.defaultSpatialSpec()),
    ) {
        AnimatedContent(
            shown.value,
            transitionSpec = { enter togetherWith exit },
            contentKey = { it?.id },
        ) {
            if (it != null) NodeView(it)
        }
    }
}

/**
 * The standard motion scheme of Material 3: springs for what moves or changes its size, and for
 * what fades. `MaterialTheme.motionScheme` is internal in Material 3 1.4, so these are its values.
 */
private object StandardMotion {
    fun <T> defaultSpatialSpec(): FiniteAnimationSpec<T> = spring(0.9f, 700f)

    fun <T> defaultEffectsSpec(): FiniteAnimationSpec<T> = spring(1f, 1600f)
}

/** For each row, the first column and the index of its cells. */
private fun rowsOf(spans: List<Int>, columns: Int): List<List<Pair<Int, Int>>> {
    val rows = mutableListOf<MutableList<Pair<Int, Int>>>()
    var column = columns
    spans.forEachIndexed { index, span ->
        if (column + span > columns) {
            rows += mutableListOf<Pair<Int, Int>>()
            column = 0
        }
        rows.last() += column to index
        column += span
    }
    return rows
}

/** Columns of the same width, and rows as high as their highest child. */
@Composable
private fun GridView(node: UiNode, widget: Widget.Grid, modifier: Modifier) {
    val columns = widget.columns
    Layout(
        content = {
            node.children.forEach { child ->
                key(child.id) { Box(propagateMinConstraints = true) { NodeView(child) } }
            }
        },
        modifier = modifier,
    ) { cells, constraints ->
        val gap = widget.gap.size(12.dp).roundToPx()
        val full =
            if (constraints.hasBoundedWidth) constraints.maxWidth
            else cells.maxOfOrNull { it.maxIntrinsicWidth(Constraints.Infinity) }.let {
                (it ?: 0) * columns + gap * (columns - 1)
            }
        val width = ((full - gap * (columns - 1)) / columns).coerceAtLeast(0)
        val spans = node.children.map { child ->
            (child.widget as? Widget.Cell)?.columns?.coerceAtMost(columns) ?: 1
        }
        fun widthOf(index: Int) = spans[index] * (width + gap) - gap
        val rows =
            rowsOf(spans, columns).map { row ->
                val height = row.maxOf { (_, index) ->
                    cells[index].maxIntrinsicHeight(widthOf(index))
                }
                row.map { (column, index) ->
                    // The cards of a row are equally high. Other things keep their height.
                    val child = node.children[index]
                    val content = if (child.widget is Widget.Cell) child.children[0] else child
                    val minHeight = if (content.widget is Widget.Card) height else 0
                    column to
                        cells[index].measure(
                            Constraints(maxWidth = widthOf(index), minHeight = minHeight)
                        )
                }
            }
        val heights = rows.map { row -> row.maxOf { (_, cell) -> cell.height } }
        layout(full, heights.sum() + gap * (rows.size - 1).coerceAtLeast(0)) {
            var y = 0
            rows.forEachIndexed { index, row ->
                row.forEach { (column, cell) -> cell.placeRelative(column * (width + gap), y) }
                y += heights[index] + gap
            }
        }
    }
}

@Composable
private fun ImageView(widget: Widget.Image, modifier: Modifier) {
    val size =
        when (val size = widget.size) {
            ImageSize.Small -> Modifier.size(48.dp)
            ImageSize.Medium -> Modifier.size(96.dp)
            is ImageSize.Wide -> Modifier.aspectRatio(size.width.toFloat() / size.height)
        }
    AsyncImage(
        model = widget.source,
        contentDescription = widget.label.ifEmpty { null },
        modifier =
            modifier
                .then(size)
                .clip(RoundedCornerShape(8.dp))
                .background(MaterialTheme.colorScheme.surfaceContainerHighest),
        contentScale = ContentScale.Crop,
    )
}

@Composable
private fun ColumnView(node: UiNode, widget: Widget.Column, modifier: Modifier) {
    val content: @Composable ColumnScope.() -> Unit = {
        val beside = if (node.scrollsItself) Modifier.padding(horizontal = Margin) else Modifier
        node.children.forEach { child ->
            NodeView(child, if (child.scrollsItself) Modifier.weight(1f) else beside)
        }
        if (node.scrollsItself && node.children.last().scrollsItself.not()) {
            // Room between the last one and the edge or the tab bar.
            Spacer(Modifier.height(Spacing))
        }
    }
    AlignText(widget.align) {
        Column(
            modifier,
            verticalArrangement = Arrangement.spacedBy(widget.gap.size(Spacing)),
            horizontalAlignment = widget.align.horizontal,
            content = content,
        )
    }
}

@Composable
private fun AlignText(align: Align, content: @Composable () -> Unit) {
    val text =
        when (align) {
            Align.Start -> TextAlign.Start
            Align.Center -> TextAlign.Center
            Align.End -> TextAlign.End
        }
    CompositionLocalProvider(LocalTextAlign provides text, content = content)
}

@Composable
private fun ListView(node: UiNode, widget: Widget.List, modifier: Modifier) {
    val state = rememberLazyListState()
    // Compose keeps the first visible row in place when rows are added above it. At
    // the top that would hide the new rows, so stay at the top instead. This runs after the
    // new rows are known, and before they are laid out.
    DisposableEffect(node.children) {
        if (state.firstVisibleItemIndex == 0 && state.firstVisibleItemScrollOffset == 0) {
            state.requestScrollToItem(0)
        }
        onDispose {}
    }
    AlignText(Align.Start) {
        LazyColumn(modifier.fillMaxSize(), state) {
            items(node.children, key = { it.id }) { row ->
                val item = Modifier.animateItem()
                if (widget.deletable) {
                    DeletableRow(node, row, item) { ListRow(node, widget, row) }
                } else {
                    ListRow(node, widget, row, item)
                }
            }
        }
    }
}

@Composable
private fun ListRow(
    list: UiNode,
    widget: Widget.List,
    row: UiNode,
    modifier: Modifier = Modifier,
) {
    if (widget.actions.isEmpty()) RowView(row, modifier) else MenuRow(list, widget, row, modifier)
}

@Composable
private fun RowView(row: UiNode, modifier: Modifier = Modifier) {
    val widget = row.widget
    if (widget is Widget.Button && row.children.isNotEmpty()) {
        // It has its own padding, so that the whole row reacts to a touch.
        NodeView(row, modifier)
    } else {
        NodeView(row, modifier.fillMaxWidth().padding(horizontal = Margin, vertical = 12.dp))
    }
}

@Composable
private fun DeletableRow(
    list: UiNode,
    row: UiNode,
    modifier: Modifier,
    content: @Composable () -> Unit,
) {
    val engine = LocalEngine.current
    val scope = rememberCoroutineScope()
    val state = rememberSwipeToDismissBoxState()
    val delete = { engine.send(list, Action.Delete(row.id)) }
    val label = stringResource(R.string.everyrust_delete)

    SwipeToDismissBox(
        state = state,
        backgroundContent = {
            Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.errorContainer) {
                Box(contentAlignment = Alignment.CenterEnd) {
                    Icon(Icons.Default.Delete, null, Modifier.padding(horizontal = Margin))
                }
            }
        },
        modifier =
            modifier.semantics {
                // For people who can't swipe.
                customActions = listOf(CustomAccessibilityAction(label) { delete(); true })
            },
        enableDismissFromStartToEnd = false,
        onDismiss = {
            if (it == SwipeToDismissBoxValue.EndToStart) delete()
            // The app decides, and may have kept the row.
            if (row in list.children) scope.launch { state.reset() }
        },
    ) {
        Surface { content() }
    }
}

/** A row with a button at its end, which opens a menu with the actions. */
@Composable
private fun MenuRow(list: UiNode, widget: Widget.List, row: UiNode, modifier: Modifier) {
    val engine = LocalEngine.current
    var isOpen by remember { mutableStateOf(false) }

    @Composable
    fun item(label: String, icon: ImageVector, action: Action) {
        DropdownMenuItem(
            text = { Text(label) },
            onClick = {
                isOpen = false
                engine.send(list, action)
            },
            leadingIcon = { Icon(icon, null) },
        )
    }

    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        RowView(row, Modifier.weight(1f))
        Box {
            IconButton({ isOpen = true }) {
                Icon(Icons.Default.MoreVert, stringResource(R.string.everyrust_menu))
            }
            DropdownMenu(isOpen, { isOpen = false }) {
                widget.actions.forEachIndexed { index, action ->
                    item(action.label, action.icon.vector(), Action.RowAction(row.id, index))
                }
                if (widget.deletable) {
                    // Also for those who don't know that they can swipe.
                    item(
                        stringResource(R.string.everyrust_delete),
                        Icons.Default.Delete,
                        Action.Delete(row.id),
                    )
                }
            }
        }
    }
}

/** Material decides where the tabs are: in a bar at the bottom, or in a rail at the side. */
@Composable
private fun TabsView(node: UiNode, selected: Int, modifier: Modifier) {
    val engine = LocalEngine.current
    val states = rememberSaveableStateHolder()
    NavigationSuiteScaffold(
        navigationSuiteItems = {
            node.children.forEachIndexed { index, tab ->
                val widget = tab.widget as? Widget.Tab ?: return@forEachIndexed
                val badge = if (widget.badge > 999) "999+" else "${widget.badge}"
                item(
                    selected = index == selected,
                    onClick = {
                        if (index != selected) {
                            node.widget = Widget.Tabs(index)
                            engine.send(node, Action.Select(index))
                        }
                    },
                    icon = { Icon(widget.icon.vector(), null) },
                    badge = if (widget.badge > 0) ({ Badge { Text(badge) } }) else null,
                    label = {
                        // A screen reader gets nothing from the icon if there is a label.
                        val spoken =
                            if (widget.badge > 0) "${widget.title}, $badge" else widget.title
                        Text(widget.title, Modifier.semantics { contentDescription = spoken })
                    },
                )
            }
        },
        modifier = modifier,
    ) {
        node.children.getOrNull(selected)?.let { tab ->
            states.SaveableStateProvider(tab.id) { NodeView(tab) }
        }
    }
}

@Composable
private fun NavigationView(node: UiNode, modifier: Modifier) {
    val engine = LocalEngine.current
    val screens = node.children
    val back = { engine.send(node, Action.Back(node.children.size - 2)) }
    if (screens.isEmpty()) return
    // The entries hold the nodes themselves, so a screen that the app has removed
    // can still be drawn while it slides away.
    NavDisplay(
        backStack = screens,
        modifier = modifier,
        onBack = { if (node.children.size > 1) back() },
        entryProvider = { screen ->
            val isRoot = screen === node.children.firstOrNull()
            NavEntry(screen, contentKey = screen.id) {
                CompositionLocalProvider(
                    LocalBack provides if (isRoot) null else back
                ) {
                    NodeView(it)
                }
            }
        },
    )
}

@Composable
private fun ScreenView(node: UiNode, title: String, modifier: Modifier) {
    val content = node.children.firstOrNull()
    val actions = node.children.firstOrNull { it.widget == Widget.Toolbar }?.children.orEmpty()
    val search = node.children.firstOrNull { it.widget is Widget.Search }
    // Material shows the main action of a screen as a floating button.
    val (main, others) = actions.partition { it.isPrimaryButton }
    val back = LocalBack.current
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    // Material's messages cover the content. They can stay for a while, and the button below
    // them can be the most important one, so the content ends above them.
    val density = LocalDensity.current
    var messageHeight by remember { mutableStateOf(0.dp) }
    val messageRoom by animateDpAsState(messageHeight)

    Scaffold(
        modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = {
            TopBar(search) {
                LargeTopAppBar(
                    title = { Text(title, Modifier.semantics { heading() }) },
                    navigationIcon = {
                        if (back != null) {
                            IconButton(back) {
                                Icon(
                                    Icons.AutoMirrored.Default.ArrowBack,
                                    stringResource(R.string.everyrust_back),
                                )
                            }
                        }
                    },
                    actions = { others.forEach { ToolbarButton(it) } },
                    colors =
                        if (search == null) {
                            TopAppBarDefaults.topAppBarColors()
                        } else {
                            // One color with the search bar, which does not know about the scroll.
                            TopAppBarDefaults.topAppBarColors(
                                scrolledContainerColor = MaterialTheme.colorScheme.surface
                            )
                        },
                    scrollBehavior = scroll,
                )
            }
        },
        snackbarHost = {
            SnackbarHost(
                LocalMessages.current,
                Modifier.onSizeChanged { messageHeight = with(density) { it.height.toDp() } },
            )
        },
        floatingActionButton = { main.forEach { MainButton(it) } },
    ) { padding ->
        val body =
            Modifier.padding(padding)
                .consumeWindowInsets(padding)
                .imePadding()
                .padding(bottom = messageRoom.coerceAtLeast(0.dp))
                .fillMaxSize()
        when {
            content == null -> {}
            content.scrollsItself -> NodeView(content, body)
            else ->
                NodeView(content, body.verticalScroll(rememberScrollState()).padding(Margin))
        }
    }
    InFrontOf(node)
}

/** The sheet and the alert of a screen. */
@Composable
private fun InFrontOf(screen: UiNode) {
    SheetView(screen, screen.children.firstOrNull { it.widget == Widget.Sheet })
    screen.children
        .firstOrNull { it.widget is Widget.Alert }
        ?.let { AlertView(it, it.widget as Widget.Alert) }
}

@Composable
private fun SheetView(screen: UiNode, sheet: UiNode?) {
    val engine = LocalEngine.current
    val scope = rememberCoroutineScope()
    val state = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    // The node itself, so that a sheet that the app has removed can still be drawn while
    // it slides away.
    var shown by remember { mutableStateOf(sheet) }
    LaunchedEffect(sheet) {
        try {
            if (sheet == null && shown != null) state.hide()
        } finally {
            shown = sheet
        }
    }
    val node = shown ?: return
    ModalBottomSheet(
        onDismissRequest = {
            if (node in screen.children) engine.send(node, Action.Close)
            // The app decides, and may have kept it.
            if (node in screen.children) scope.launch { state.show() }
        },
        sheetState = state,
    ) {
        node.children.firstOrNull()?.let { SheetScreen(it) }
    }
}

/** A sheet has a title and actions like a screen, but no bar of its own. */
@Composable
private fun ColumnScope.SheetScreen(screen: UiNode) {
    val title = (screen.widget as? Widget.Screen)?.title ?: return
    val content = screen.children.firstOrNull() ?: return
    val actions = screen.children.firstOrNull { it.widget == Widget.Toolbar }?.children.orEmpty()
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Margin),
        horizontalArrangement = Arrangement.spacedBy(Spacing),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            title,
            Modifier.weight(1f).semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        actions.forEach { ToolbarButton(it) }
    }
    val body = Modifier.weight(1f, fill = false).imePadding()
    if (content.scrollsItself) {
        NodeView(content, body)
    } else {
        NodeView(content, body.verticalScroll(rememberScrollState()).padding(Margin))
    }
    InFrontOf(screen)
}

@Composable
private fun AlertView(node: UiNode, widget: Widget.Alert) {
    val engine = LocalEngine.current
    val close = { engine.send(node, Action.Close) }
    AlertDialog(
        onDismissRequest = close,
        title = { Text(widget.title) },
        text = if (widget.message.isEmpty()) null else ({ Text(widget.message) }),
        dismissButton = { TextButton(close) { Text(widget.close) } },
        confirmButton = {
            node.children.forEach { child ->
                val button = child.widget as? Widget.Button ?: return@forEach
                // Every button of a dialog is a text button in Material. The place says which
                // one is the main one.
                val style =
                    if (button.style == ButtonStyle.Primary) ButtonStyle.Standard else button.style
                ButtonView(child, button.copy(style = style), Modifier)
            }
        },
    )
}

/** The search bar stays below the title, also when that gets smaller. */
@Composable
private fun TopBar(search: UiNode?, title: @Composable () -> Unit) {
    if (search == null) {
        title()
    } else {
        Column(Modifier.background(MaterialTheme.colorScheme.surface)) {
            title()
            // As far from the sides as the title, such as next to a camera.
            val sides = TopAppBarDefaults.windowInsets.only(WindowInsetsSides.Horizontal)
            SearchView(
                search,
                Modifier.windowInsetsPadding(sides)
                    .padding(horizontal = Margin)
                    .padding(bottom = 8.dp),
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SearchView(node: UiNode, modifier: Modifier) {
    val widget = node.widget as? Widget.Search ?: return
    val engine = LocalEngine.current
    val keyboard = LocalSoftwareKeyboardController.current
    fun change(text: String) {
        if (text == widget.value) return
        // Rust assumes that the bar shows this until it says otherwise.
        node.widget = widget.copy(value = text)
        engine.send(node, Action.Change(text))
    }
    // The app shows the results below it, so it never opens to show its own.
    SearchBar(
        inputField = {
            SearchBarDefaults.InputField(
                query = widget.value,
                onQueryChange = ::change,
                onSearch = { keyboard?.hide() },
                expanded = false,
                onExpandedChange = {},
                placeholder = { Text(widget.label, maxLines = 1) },
                leadingIcon = { Icon(Icons.Default.Search, null) },
                trailingIcon =
                    if (widget.value.isEmpty()) {
                        null
                    } else {
                        {
                            IconButton({ change("") }) {
                                Icon(
                                    Icons.Default.Clear,
                                    stringResource(R.string.everyrust_clear_search),
                                )
                            }
                        }
                    },
            )
        },
        expanded = false,
        onExpandedChange = {},
        modifier = modifier.fillMaxWidth(),
        windowInsets = WindowInsets(0),
    ) {}
}

@Composable
private fun ToolbarButton(node: UiNode) {
    val engine = LocalEngine.current
    val widget = node.widget as? Widget.Button
    if (widget?.icon == null) {
        NodeView(node)
    } else {
        IconButton({ engine.send(node, Action.Press) }, enabled = !widget.disabled) {
            Icon(widget.icon.vector(), widget.label)
        }
    }
}

@Composable
private fun MainButton(node: UiNode) {
    val engine = LocalEngine.current
    val widget = node.widget as? Widget.Button ?: return
    val press = { if (!widget.disabled) engine.send(node, Action.Press) }
    val shape = LocalTheme.current?.buttons?.shape
    // Material has no floating button that is disabled.
    val modifier =
        if (widget.disabled) Modifier.alpha(DisabledAlpha).semantics { disabled() } else Modifier
    if (widget.icon == null) {
        ExtendedFloatingActionButton(
            press,
            modifier,
            shape = shape ?: FloatingActionButtonDefaults.extendedFabShape,
        ) { Text(widget.label) }
    } else {
        FloatingActionButton(press, modifier, shape ?: FloatingActionButtonDefaults.shape) {
            Icon(widget.icon.vector(), widget.label)
        }
    }
}

private val UiNode.isPrimaryButton
    get() = (widget as? Widget.Button)?.style == ButtonStyle.Primary

/** A list has no height of its own inside something that scrolls. */
private val UiNode.scrollsItself: Boolean
    get() =
        when (widget) {
            is Widget.List,
            is Widget.Tabs,
            is Widget.Navigation -> true
            is Widget.Column,
            is Widget.Row,
            is Widget.Animated -> children.any { it.scrollsItself }
            else -> false
        }

private fun Gap.size(standard: Dp): Dp =
    when (this) {
        Gap.None -> 0.dp
        Gap.Small -> 4.dp
        Gap.Standard -> standard
        Gap.Large -> 24.dp
    }

private val Align.horizontal: Alignment.Horizontal
    get() =
        when (this) {
            Align.Start -> Alignment.Start
            Align.Center -> Alignment.CenterHorizontally
            Align.End -> Alignment.End
        }

private val Align.vertical: Alignment.Vertical
    get() =
        when (this) {
            Align.Start -> Alignment.Top
            Align.Center -> Alignment.CenterVertically
            Align.End -> Alignment.Bottom
        }

@Composable
private fun IconName.vector(): ImageVector =
    when (this) {
        IconName.Add -> Icons.Default.Add
        IconName.Cart -> Icons.Default.ShoppingCart
        IconName.Collapse -> Icons.Default.KeyboardArrowUp
        IconName.Delete -> Icons.Default.Delete
        IconName.Edit -> Icons.Default.Edit
        IconName.Expand -> Icons.Default.KeyboardArrowDown
        IconName.Filter -> ImageVector.vectorResource(R.drawable.everyrust_filter)
        IconName.List -> Icons.AutoMirrored.Default.List
        IconName.Note -> ImageVector.vectorResource(R.drawable.everyrust_note)
        IconName.Search -> Icons.Default.Search
        IconName.Settings -> Icons.Default.Settings
        IconName.Star -> Icons.Default.Star
    }
