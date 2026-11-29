import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Top bar integration for T-Generation Tracker.
// Renders a minimalist theme-adaptive icon in Omarchy's top bar, exposes a
// tooltip with current rank and win streak (or status indicator when not loaded),
// and opens the compact popup or expanded analytics window.
BarWidget {
  id: root
  moduleName: "community.tgeneration-tracker"

  readonly property string pluginDir: decodeURIComponent(
    String(Qt.resolvedUrl("../..")).replace(/^file:\/\//, "").replace(/\/$/, ""))

  readonly property bool opened: panelLoader.item ? panelLoader.item.opened === true : false
  readonly property bool popoutSwitchClosing: panelLoader.item ? panelLoader.item.popoutSwitchClosing === true : false

  function injectTargets() {
    if (panelLoader.item) {
      var target = panelLoader.item
      if ("bar" in target) target.bar = root.bar
      if ("settings" in target) target.settings = root.settings
      if ("anchorItem" in target) target.anchorItem = button
      if ("hostWidget" in target) target.hostWidget = root
      if ("service" in target) target.service = service
      if ("expandedWindow" in target) target.expandedWindow = expandedLoader.item
    }
    if (expandedLoader.item) {
      expandedLoader.item.service = service
      expandedLoader.item.hostWidget = root
    }
  }

  function open() {
    if (service.settings && service.settings.default_view_mode === "expanded" && !service.setupRequired) {
      openExpanded("overview")
      return
    }
    if (panelLoader.item && panelLoader.item.open) panelLoader.item.open()
  }

  function close() {
    if (panelLoader.item && panelLoader.item.close) panelLoader.item.close()
  }

  function togglePanel() {
    if (root.opened) {
      close()
    } else if (service.settings && service.settings.default_view_mode === "expanded" && !service.setupRequired) {
      openExpanded("overview")
    } else if (panelLoader.item && panelLoader.item.toggle) {
      panelLoader.item.toggle()
    }
  }

  function openExpanded(tabName, selectedDate) {
    close()
    if (!expandedLoader.item) return
    expandedLoader.item.showTab(tabName || "overview", selectedDate || "")
  }

  function closeForPopoutSwitch() {
    if (panelLoader.item && panelLoader.item.closeForPopoutSwitch)
      panelLoader.item.closeForPopoutSwitch()
  }

  function refresh() {
    service.refresh(true)
  }

  readonly property string computedTooltip: {
    if (!service.ready && service.loading) return "T-Generation Tracker — Загрузка данных..."
    if (service.setupRequired) return "T-Generation Tracker — Нажмите для настройки"
    if (!service.studentFound) {
      return service.errorMessage !== ""
        ? "T-Generation Tracker — Данные не загружены"
        : "T-Generation Tracker — Нажмите для выбора ученика"
    }
    var place = service.personal && service.personal.place ? "#" + service.personal.place : "#—"
    var total = service.personal && service.personal.total_participants ? "/" + service.personal.total_participants : ""
    var score = service.personal && service.personal.official_score !== undefined ? service.personal.official_score + " б." : ""
    var streakDays = service.streak && service.streak.current_streak !== undefined ? service.streak.current_streak : 0
    var statusTag = service.offline ? " (офлайн)" : ""
    return "T-Generation Tracker" + statusTag + "\nМесто: " + place + total + " • " + score + "\nВинстрик: " + streakDays + " дн."
  }

  readonly property bool showAttentionDot: !service.ready || service.setupRequired || !service.studentFound || service.offline
  readonly property color dotColor: {
    if (!service.ready || service.loading) return Commons.Color.muted
    if (service.setupRequired || !service.studentFound) return Commons.Color.accent
    if (service.offline) return root.bar ? root.bar.urgent : Commons.Color.urgent
    return Commons.Color.accent
  }

  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  onBarChanged: injectTargets()
  onSettingsChanged: injectTargets()

  TrackerService {
    id: service
    pluginDir: root.pluginDir
  }

  Loader {
    id: panelLoader
    active: true
    source: Qt.resolvedUrl("TrackerPanel.qml")
    visible: false
    onLoaded: {
      root.injectTargets()
      Qt.callLater(root.injectTargets)
    }
  }

  Loader {
    id: expandedLoader
    active: true
    source: Qt.resolvedUrl("ExpandedWindow.qml")
    visible: false
    onLoaded: {
      root.injectTargets()
      Qt.callLater(root.injectTargets)
    }
  }

  IpcHandler {
    target: "community.tgeneration-tracker"
    function open(): void { root.open() }
    function close(): void { root.close() }
    function show(): void { root.open() }
    function hide(): void { root.close() }
    function toggle(): void { root.togglePanel() }
    function refresh(): void { root.broadcast("refresh") }
    function expand(): void { root.openExpanded("overview") }
  }

  BarIconButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    slotSize: Style.bar.iconSlot
    // Empty component lets our Canvas shield+T icon align cleanly with the bar.
    iconComponent: emptyIcon
    tooltipText: root.computedTooltip

    Component { id: emptyIcon; Item {} }

    Canvas {
      id: tShieldIcon
      readonly property real iconDim: Math.max(14, Math.min(Style.bar.iconCanvas, button.height - 6))
      width: iconDim
      height: iconDim
      anchors.horizontalCenter: parent.horizontalCenter
      y: Math.round((parent.height - height) / 2) + Style.space(1)
      scale: button.pressScale
      antialiasing: true

      readonly property color fg: button.active && button.useActiveColor ? button.activeColor : button.foreground
      readonly property real iconOpacity: service.studentFound ? 0.95 : 0.65

      onFgChanged: requestPaint()
      onIconOpacityChanged: requestPaint()
      onWidthChanged: requestPaint()
      onHeightChanged: requestPaint()

      onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        ctx.clearRect(0, 0, width, height)

        var sx = width / 16.0
        var sy = height / 16.0
        ctx.save()
        ctx.scale(sx, sy)
        ctx.globalAlpha = iconOpacity

        // Shield silhouette (T-Generation style)
        ctx.fillStyle = fg
        ctx.beginPath()
        ctx.moveTo(3.2, 1.5)
        ctx.lineTo(12.8, 1.5)
        ctx.quadraticCurveTo(14.3, 1.5, 14.3, 3.0)
        ctx.lineTo(14.3, 8.6)
        ctx.quadraticCurveTo(14.3, 12.2, 8.0, 15.0)
        ctx.quadraticCurveTo(1.7, 12.2, 1.7, 8.6)
        ctx.lineTo(1.7, 3.0)
        ctx.quadraticCurveTo(1.7, 1.5, 3.2, 1.5)
        ctx.closePath()
        ctx.fill()

        // Bold geometric "T" cutout
        ctx.globalCompositeOperation = "destination-out"
        ctx.fillStyle = "#000000"
        // Top crossbar
        ctx.fillRect(4.4, 4.3, 7.2, 2.2)
        // Vertical stem
        ctx.fillRect(6.9, 6.2, 2.2, 5.7)

        ctx.restore()
      }
    }

    onPressed: function(b) {
      if (b === Qt.MiddleButton) root.refresh()
      else if (b === Qt.RightButton) root.openExpanded("overview")
      else root.togglePanel()
    }
  }

  Rectangle {
    id: statusDot
    enabled: false
    visible: root.showAttentionDot
    z: button.z + 1
    anchors.right: button.right
    anchors.rightMargin: Style.space(3)
    anchors.top: button.top
    anchors.topMargin: Style.space(5)
    width: Style.space(5)
    height: width
    radius: width / 2
    color: root.dotColor
  }
}
