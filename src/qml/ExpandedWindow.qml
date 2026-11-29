import QtQuick
import Quickshell
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Full analytics FloatingWindow hosted inside the same plugin.
FloatingWindow {
  id: win

  property var service: null
  property var hostWidget: null
  property string activeTab: "overview" // "overview" | "tasks" | "leaderboard" | "activity" | "settings"
  property string requestedDate: ""

  readonly property color fg: Commons.Color.foreground
  readonly property color dimFg: Qt.rgba(fg.r, fg.g, fg.b, 0.62)
  readonly property color accent: Commons.Color.accent

  function showTab(tabName, dateStr) {
    activeTab = tabName || "overview"
    requestedDate = dateStr || ""
    // Hyprland close (SUPER+W) leaves visible=true with no window behind it,
    // so toggle false->true to reliably remap and focus the window.
    win.visible = false
    win.visible = true
    if (activeTab === "activity" && requestedDate !== "") {
      Qt.callLater(function() { activityView.selectDateByString(requestedDate) })
    }
  }

  title: "T-Generation Tracker"
  color: Commons.Color.background
  implicitWidth: 1020
  implicitHeight: 680
  minimumSize: Qt.size(640, 480)
  visible: false

  Item {
    anchors.fill: parent
    anchors.margins: Style.space(18)
    focus: true
    Keys.onEscapePressed: win.visible = false

    Column {
      anchors.fill: parent
      spacing: Style.space(12)

      // Header bar
      Row {
        width: parent.width
        spacing: Style.space(10)

        Column {
          width: parent.width - rightControls.width - Style.space(10)
          anchors.verticalCenter: parent.verticalCenter
          spacing: Style.space(2)

          Text {
            text: "T-GENERATION TRACKER"
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
            color: win.accent
          }
          Text {
            width: parent.width
            elide: Text.ElideRight
            text: {
              if (!win.service || !win.service.studentFound) return "Профиль не выбран"
              var cname = win.service.meta && win.service.meta.course_name ? win.service.meta.course_name : ""
              return win.service.personal.name + "  •  " + cname
            }
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.title
            font.bold: true
            color: win.fg
          }
        }

        Row {
          id: rightControls
          spacing: Style.space(6)
          anchors.verticalCenter: parent.verticalCenter

          Text {
            anchors.verticalCenter: parent.verticalCenter
            text: (win.service && win.service.offline ? "Офлайн • " : "") + "Обновлено: " + (win.service ? win.service.updatedAtHhmm : "--:--")
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            color: win.service && win.service.offline ? Commons.Color.urgent : win.dimFg
          }

          Button {
            text: win.service && win.service.loading ? "Обновление..." : "↻ Обновить"
            bordered: true
            fontSize: Style.font.caption
            foreground: win.fg
            accent: win.accent
            onClicked: if (win.service) win.service.refresh(true)
          }

          Button {
            text: "✕"
            fontSize: Style.font.caption
            foreground: win.fg
            onClicked: win.visible = false
          }
        }
      }

      // Tab bar
      Row {
        width: parent.width
        spacing: Style.space(6)

        Repeater {
          model: [
            { id: "overview", label: "Обзор и динамика" },
            { id: "tasks", label: "Задачи" },
            { id: "leaderboard", label: "Рейтинг" },
            { id: "activity", label: "Активность и Streak" },
            { id: "settings", label: "Настройки" }
          ]
          Button {
            required property var modelData
            text: modelData.label
            selected: win.activeTab === modelData.id
            bordered: true
            fontSize: Style.font.bodySmall
            foreground: win.fg
            accent: win.accent
            onClicked: win.activeTab = modelData.id
          }
        }
      }

      PanelSeparator { foreground: win.fg }

      // Active view container
      Item {
        width: parent.width
        height: parent.height - Style.space(102)

        Dashboard {
          anchors.fill: parent
          visible: win.activeTab === "overview"
          service: win.service
          onOpenTabRequested: function(t) { win.activeTab = t }
        }

        Tasks {
          anchors.fill: parent
          visible: win.activeTab === "tasks"
          service: win.service
        }

        Leaderboard {
          anchors.fill: parent
          visible: win.activeTab === "leaderboard"
          service: win.service
        }

        ActivityHeatmap {
          id: activityView
          anchors.fill: parent
          visible: win.activeTab === "activity"
          service: win.service
          initialDate: win.requestedDate
        }

        Settings {
          anchors.fill: parent
          visible: win.activeTab === "settings"
          service: win.service
        }
      }
    }
  }
}
