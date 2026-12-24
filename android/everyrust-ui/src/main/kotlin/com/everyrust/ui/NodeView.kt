@file:OptIn(ExperimentalMaterial3Api::class)

package com.everyrust.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LargeTopAppBar
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay
import kotlinx.coroutines.launch

internal val LocalEngine = staticCompositionLocalOf<Engine> { error("no engine") }

/** Goes back to the previous screen, or null on the first one. */
private val LocalBack = compositionLocalOf<(() -> Unit)?> { null }

private val Spacing = 8.dp
private val Margin = 16.dp

@Composable
internal fun NodeView(node: UiNode, modifier: Modifier = Modifier) {
    when (val widget = node.widget) {
        is Widget.Text -> TextView(widget, modifier)
        is Widget.Button -> ButtonView(node, widget, modifier)
        is Widget.TextField -> TextFieldView(node, widget, modifier)
        is Widget.Icon ->
            Icon(widget.name.vector(), widget.label.ifEmpty { null }, modifier)
        is Widget.Row ->
            Row(
                modifier,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                node.children.forEach { NodeView(it) }
            }
        is Widget.Column -> ColumnView(node, modifier)
        is Widget.List -> ListView(node, widget.deletable, modifier)
        is Widget.Tabs -> TabsView(node, widget.selected, modifier)
        is Widget.Navigation -> NavigationView(node, modifier)
        is Widget.Screen -> ScreenView(node, widget.title, modifier)
        // Their parents draw these.
        is Widget.Tab,
        is Widget.Toolbar -> node.children.forEach { NodeView(it, modifier) }
    }
}

@Composable
private fun TextView(widget: Widget.Text, modifier: Modifier) {
    val type = MaterialTheme.typography
    when (widget.style) {
        TextStyle.Title ->
            Text(widget.value, modifier.semantics { heading() }, style = type.headlineMedium)
        TextStyle.Headline -> Text(widget.value, modifier, style = type.bodyLarge)
        TextStyle.Body -> Text(widget.value, modifier, style = type.bodyLarge)
        TextStyle.Caption ->
            Text(
                widget.value,
                modifier,
                style = type.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
    }
}

@Composable
private fun ButtonView(node: UiNode, widget: Widget.Button, modifier: Modifier) {
    val engine = LocalEngine.current
    val press = { engine.send(node, Action.Press) }
    val label: @Composable () -> Unit = {
        widget.icon?.let { Icon(it.vector(), null, Modifier.padding(end = Spacing)) }
        Text(widget.label)
    }
    when {
        node.children.isNotEmpty() ->
            Box(
                modifier
                    .fillMaxWidth()
                    .clickable(onClickLabel = widget.label, role = Role.Button, onClick = press)
                    .padding(horizontal = Margin, vertical = 12.dp)
            ) {
                node.children.forEach { NodeView(it) }
            }
        widget.style == ButtonStyle.Primary -> Button(press, modifier) { label() }
        widget.style == ButtonStyle.Destructive ->
            TextButton(
                press,
                modifier,
                colors =
                    ButtonDefaults.textButtonColors(
                        contentColor = MaterialTheme.colorScheme.error
                    ),
            ) {
                label()
            }
        else -> TextButton(press, modifier) { label() }
    }
}

@Composable
private fun TextFieldView(node: UiNode, widget: Widget.TextField, modifier: Modifier) {
    val engine = LocalEngine.current
    OutlinedTextField(
        value = widget.value,
        onValueChange = { text ->
            if (text != widget.value) {
                // Rust assumes that the field shows this until it says otherwise.
                node.widget = widget.copy(value = text)
                engine.send(node, Action.Change(text))
            }
        },
        modifier = modifier.fillMaxWidth(),
        label = { Text(widget.label) },
        singleLine = !widget.multiline,
        minLines = if (widget.multiline) 3 else 1,
    )
}

@Composable
private fun ColumnView(node: UiNode, modifier: Modifier) {
    val content: @Composable ColumnScope.() -> Unit = {
        val beside = if (node.scrollsItself) Modifier.padding(horizontal = Margin) else Modifier
        node.children.forEach { child ->
            NodeView(child, if (child.scrollsItself) Modifier.weight(1f) else beside)
        }
    }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(Spacing), content = content)
}

@Composable
private fun ListView(node: UiNode, deletable: Boolean, modifier: Modifier) {
    val state = rememberLazyListState()
    // Compose keeps the first visible row in place when rows are added above it. At
    // the top that would hide the new rows, so stay at the top instead.
    remember(node.children) {
        Snapshot.withoutReadObservation {
            if (state.firstVisibleItemIndex == 0 && state.firstVisibleItemScrollOffset == 0) {
                state.requestScrollToItem(0)
            }
        }
    }
    LazyColumn(modifier.fillMaxSize(), state) {
        items(node.children, key = { it.id }) { row ->
            val item = Modifier.animateItem()
            if (deletable) DeletableRow(node, row, item) else RowView(row, item)
        }
    }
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
private fun DeletableRow(list: UiNode, row: UiNode, modifier: Modifier) {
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
        Surface { RowView(row) }
    }
}

@Composable
private fun TabsView(node: UiNode, selected: Int, modifier: Modifier) {
    val engine = LocalEngine.current
    val states = rememberSaveableStateHolder()
    Scaffold(
        modifier,
        bottomBar = {
            NavigationBar {
                node.children.forEachIndexed { index, tab ->
                    val widget = tab.widget as? Widget.Tab ?: return@forEachIndexed
                    NavigationBarItem(
                        selected = index == selected,
                        onClick = {
                            if (index != selected) {
                                node.widget = Widget.Tabs(index)
                                engine.send(node, Action.Select(index))
                            }
                        },
                        icon = { Icon(widget.icon.vector(), null) },
                        label = { Text(widget.title) },
                    )
                }
            }
        },
    ) { padding ->
        // Only the bar at the bottom is drawn here. The screens draw their own top.
        val bottom = PaddingValues(bottom = padding.calculateBottomPadding())
        node.children.getOrNull(selected)?.let { tab ->
            states.SaveableStateProvider(tab.id) {
                NodeView(tab, Modifier.padding(bottom).consumeWindowInsets(bottom))
            }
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
    // Material shows the main action of a screen as a floating button.
    val (main, others) = actions.partition { it.isPrimaryButton }
    val back = LocalBack.current
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()

    Scaffold(
        modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = {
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
                scrollBehavior = scroll,
            )
        },
        floatingActionButton = { main.forEach { MainButton(it) } },
    ) { padding ->
        val body = Modifier.padding(padding).consumeWindowInsets(padding).imePadding().fillMaxSize()
        when {
            content == null -> {}
            content.scrollsItself -> NodeView(content, body)
            else ->
                NodeView(content, body.verticalScroll(rememberScrollState()).padding(Margin))
        }
    }
}

@Composable
private fun ToolbarButton(node: UiNode) {
    val engine = LocalEngine.current
    val widget = node.widget as? Widget.Button
    if (widget?.icon == null) {
        NodeView(node)
    } else {
        IconButton({ engine.send(node, Action.Press) }) {
            Icon(widget.icon.vector(), widget.label)
        }
    }
}

@Composable
private fun MainButton(node: UiNode) {
    val engine = LocalEngine.current
    val widget = node.widget as? Widget.Button ?: return
    val press = { engine.send(node, Action.Press) }
    if (widget.icon == null) {
        ExtendedFloatingActionButton(press) { Text(widget.label) }
    } else {
        FloatingActionButton(press) { Icon(widget.icon.vector(), widget.label) }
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
            is Widget.Row -> children.any { it.scrollsItself }
            else -> false
        }

@Composable
private fun IconName.vector(): ImageVector =
    when (this) {
        IconName.Add -> Icons.Default.Add
        IconName.Delete -> Icons.Default.Delete
        IconName.Edit -> Icons.Default.Edit
        IconName.List -> Icons.AutoMirrored.Default.List
        IconName.Note -> ImageVector.vectorResource(R.drawable.everyrust_note)
        IconName.Search -> Icons.Default.Search
        IconName.Settings -> Icons.Default.Settings
    }
