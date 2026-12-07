import QtQuick
import Quickshell
import QtQuick.Layouts
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Expanded v2 dashboard. Data comes from tgen-daemon, not from Python/HTTP.
FloatingWindow {
  id: win
  property var service: null
  property var hostWidget: null
  property string activeTab: "overview"

  title: "T-Generation Tracker"
  color: Color.background
  implicitWidth: 980
  implicitHeight: 660
  minimumSize: Qt.size(620, 440)
  visible: false

  readonly property color fg: Color.foreground
  readonly property color dimFg: Qt.rgba(fg.r, fg.g, fg.b, 0.62)
  readonly property color accent: Color.accent
  readonly property color urgent: Color.urgent

  function showTab(tabName) {
    activeTab = tabName || "overview"
    visible = false
    visible = true
  }

  function tabButton(label, id) {
    return { label: label, id: id }
  }

  ColumnLayout {
    anchors.fill: parent
    anchors.margins: Style.space(18)
    spacing: Style.space(12)

    RowLayout {
      Layout.fillWidth: true
      spacing: Style.space(10)

      ColumnLayout {
        Layout.fillWidth: true
        spacing: Style.space(2)
        Text {
          text: "T-GENERATION TRACKER"
          color: win.accent
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
        }
        Text {
          Layout.fillWidth: true
          elide: Text.ElideRight
          text: win.service && win.service.studentName !== ""
            ? win.service.studentName + "  •  " + win.service.course
            : "Профиль не выбран"
          color: win.fg
          font.family: Style.font.family
          font.pixelSize: Style.font.title
          font.bold: true
        }
      }

      Text {
        text: win.service ? ("обновлено " + win.service.lastUpdated) : "--:--"
        color: win.dimFg
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
      }
      ActionButton {
        label: "Обновить"
        onClicked: win.service.refresh()
      }
    }

    RowLayout {
      Layout.fillWidth: true
      spacing: Style.space(4)
      Repeater {
        model: [
          { id: "overview", label: "Обзор" },
          { id: "activity", label: "Активность" },
          { id: "deadlines", label: "Дедлайны" },
          { id: "runs", label: "Посылки" },
          { id: "settings", label: "Настройки" }
        ]
        Rectangle {
          required property var modelData
          Layout.preferredWidth: tabText.implicitWidth + Style.space(20)
          Layout.preferredHeight: Style.space(28)
          radius: Style.cornerRadius
          color: win.activeTab === modelData.id
            ? Color.accent : Util.alpha(Color.foreground, 0.08)
          border.width: 1
          border.color: Util.alpha(Color.foreground, 0.16)
          Text {
            id: tabText
            anchors.centerIn: parent
            text: modelData.label
            color: win.activeTab === modelData.id
              ? Color.background : win.fg
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
            font.bold: true
          }
          MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: win.activeTab = modelData.id
          }
        }
      }
      Item { Layout.fillWidth: true }
    }

    Rectangle {
      Layout.fillWidth: true
      Layout.preferredHeight: 1
      color: Color.muted
      opacity: 0.35
    }

    Flickable {
      Layout.fillWidth: true
      Layout.fillHeight: true
      clip: true
      contentWidth: content.width
      contentHeight: content.implicitHeight
      boundsBehavior: Flickable.StopAtBounds

      ColumnLayout {
        id: content
        width: parent.width
        spacing: Style.space(12)

        // Overview
        ColumnLayout {
          visible: win.activeTab === "overview"
          Layout.fillWidth: true
          spacing: Style.space(10)

          RowLayout {
            Layout.fillWidth: true
            spacing: Style.space(8)
            Kpi {
              Layout.fillWidth: true
              Layout.minimumWidth: 120
              Layout.preferredHeight: Style.space(72)
              label: "МЕСТО"
              value: win.service && win.service.personal.place
                ? "#" + win.service.personal.place : "#—"
            }
            Kpi {
              Layout.fillWidth: true
              Layout.minimumWidth: 120
              Layout.preferredHeight: Style.space(72)
              label: "БАЛЛЫ"
              value: win.service && win.service.personal.score !== undefined
                ? String(win.service.personal.score) : "—"
            }
            Kpi {
              Layout.fillWidth: true
              Layout.minimumWidth: 120
              Layout.preferredHeight: Style.space(72)
              label: "ВИНСТРИК"
              value: win.service && win.service.streak.current !== undefined
                ? win.service.streak.current + " дн." : "0 дн."
              valueColor: win.accent
            }
            Kpi {
              Layout.fillWidth: true
              Layout.minimumWidth: 120
              Layout.preferredHeight: Style.space(72)
              label: "ЗАДАЧ"
              value: win.service && win.service.streak.total_solved !== undefined
                ? String(win.service.streak.total_solved) : "0"
            }
          }

          Text {
            text: "КАЛЕНДАРЬ АКТИВНОСТИ • 6 МЕСЯЦЕВ"
            color: win.dimFg
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
          }
          Flickable {
            id: overviewHeatmapScroll
            Layout.fillWidth: true
            Layout.preferredHeight: overviewHeatmap.implicitHeight
            contentWidth: overviewHeatmap.implicitWidth
            contentHeight: overviewHeatmap.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Heatmap {
              id: overviewHeatmap
              weeks: win.service ? win.service.heatmap.weeks : []
              cellSize: 12
              gap: 3
              showHover: true
            }
          }

          Text {
            text: "БЛИЖАЙШИЕ ДЕДЛАЙНЫ"
            color: win.dimFg
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
          }
          ColumnLayout {
            Layout.fillWidth: true
            spacing: Style.space(4)
            Repeater {
              model: win.service ? win.service.deadlines.slice(0, 1) : []
              Rectangle {
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredHeight: Style.space(34)
                radius: Style.cornerRadius
                color: Util.alpha(Color.foreground, 0.08)
                border.width: 1
                border.color: win.service.isDeadlineUrgent(modelData)
                  ? win.urgent : Color.muted
                Text {
                  anchors.left: parent.left
                  anchors.leftMargin: Style.space(8)
                  anchors.verticalCenter: parent.verticalCenter
                  text: modelData.title
                  color: win.fg
                  font.family: Style.font.family
                  font.pixelSize: Style.font.bodySmall
                }
                Text {
                  anchors.right: parent.right
                  anchors.rightMargin: Style.space(8)
                  anchors.verticalCenter: parent.verticalCenter
                  text: win.service.formatDeadline(modelData.due_at)
                  color: win.service.isDeadlineUrgent(modelData) ? win.urgent : win.dimFg
                  font.family: Style.font.family
                  font.pixelSize: Style.font.caption
                  font.bold: true
                }
              }
            }
            Text {
              visible: !win.service || win.service.deadlines.length === 0
              text: "нет данных — выполни `tgen sync`"
              color: win.dimFg
              font.family: Style.font.family
              font.pixelSize: Style.font.bodySmall
            }
          }
        }

        // Activity
        ColumnLayout {
          visible: win.activeTab === "activity"
          Layout.fillWidth: true
          spacing: Style.space(8)
          Text {
            text: "КАЛЕНДАРЬ АКТИВНОСТИ • 6 МЕСЯЦЕВ"
            color: win.dimFg
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
          }
          Flickable {
            id: heatmapScroll
            Layout.fillWidth: true
            Layout.preferredHeight: heatmap.implicitHeight
            contentWidth: heatmap.implicitWidth
            contentHeight: heatmap.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Heatmap {
              id: heatmap
              weeks: win.service ? win.service.heatmap.weeks : []
              cellSize: 12
              gap: 3
              showHover: true
            }
          }
          RowLayout {
            spacing: Style.space(4)
            Text {
              text: "меньше"
              color: win.dimFg
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
            }
            Repeater {
              model: [
                Util.alpha(Color.foreground, 0.06),
                Util.alpha(Color.accent, 0.28),
                Util.alpha(Color.accent, 0.5),
                Util.alpha(Color.accent, 0.72),
                Util.alpha(Color.accent, 1.0)
              ]
              Rectangle {
                required property var modelData
                Layout.preferredWidth: 11
                Layout.preferredHeight: 11
                radius: 2
                color: modelData
              }
            }
            Text {
              text: "больше"
              color: win.dimFg
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
            }
            Item { Layout.fillWidth: true }
            Text {
              text: win.service
                ? ("active " + win.service.streak.active_days + " дн. • solved "
                   + win.service.streak.total_solved)
                : ""
              color: win.fg
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
            }
          }
        }

        // Deadlines
        ColumnLayout {
          visible: win.activeTab === "deadlines"
          Layout.fillWidth: true
          spacing: Style.space(4)
          Repeater {
            model: win.service ? win.service.deadlines : []
            Rectangle {
              required property var modelData
              Layout.fillWidth: true
              Layout.preferredHeight: Style.space(36)
              radius: Style.cornerRadius
              color: Util.alpha(Color.foreground, 0.08)
              border.width: 1
              border.color: win.service.isDeadlineUrgent(modelData)
                ? win.urgent : Color.muted
              Text {
                anchors.left: parent.left
                anchors.leftMargin: Style.space(10)
                anchors.verticalCenter: parent.verticalCenter
                text: (modelData.contest_ids ? modelData.contest_ids.join(", ") : modelData.contest_id) + " • " + modelData.title
                color: win.fg
                font.family: Style.font.family
                font.pixelSize: Style.font.bodySmall
              }
              Text {
                anchors.right: parent.right
                anchors.rightMargin: Style.space(10)
                anchors.verticalCenter: parent.verticalCenter
                text: win.service.formatDeadline(modelData.due_at)
                color: win.service.isDeadlineUrgent(modelData) ? win.urgent : win.dimFg
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
                font.bold: true
              }
            }
          }
        }

        // Runs
        ColumnLayout {
          visible: win.activeTab === "runs"
          Layout.fillWidth: true
          spacing: Style.space(4)
          Repeater {
            model: win.service ? win.service.recentRuns : []
            Rectangle {
              required property var modelData
              Layout.fillWidth: true
              Layout.preferredHeight: Style.space(32)
              radius: Style.cornerRadius
              color: Util.alpha(Color.foreground, 0.08)
              Text {
                anchors.left: parent.left
                anchors.leftMargin: Style.space(10)
                anchors.verticalCenter: parent.verticalCenter
                text: "run " + modelData.run_id + " • contest " + modelData.contest_id
                  + " • prob " + modelData.prob_id
                color: win.fg
                font.family: Style.font.family
                font.pixelSize: Style.font.bodySmall
              }
              Text {
                anchors.right: parent.right
                anchors.rightMargin: Style.space(10)
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.verdict + (modelData.score !== null ? " • " + modelData.score : "")
                color: win.service.verdictColor(modelData.verdict)
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
                font.bold: true
              }
            }
          }
          Text {
            visible: !win.service || win.service.recentRuns.length === 0
            text: "нет посылок — выполни `tgen sync`"
            color: win.dimFg
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
          }
        }

        // Settings / diagnostics
        ColumnLayout {
          visible: win.activeTab === "settings"
          Layout.fillWidth: true
          spacing: Style.space(6)
          Text {
            text: "ПРОФИЛЬ"
            color: win.dimFg
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
          }
          Text {
            text: win.service
              ? ("студент: " + (win.service.studentName || "—")
                 + "\nкурс: " + win.service.course + " / " + win.service.filter
                 + "\nauth: " + win.service.authMethod
                 + "\ndaemon: " + (win.service.error === "" ? "connected" : win.service.error))
              : "service не подключён"
            color: win.fg
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
            wrapMode: Text.Wrap
          }
          Text {
            text: "Настройки меняются через ~/.config/tgen/config.toml\n"
              + "Синхронизация: tgen sync\n"
              + "Вход: tgen auth login --contest 25010\n"
              + "API key: tgen auth api-key"
            color: win.dimFg
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
            wrapMode: Text.Wrap
          }
        }

        Item { Layout.preferredHeight: Style.space(12) }
      }
    }
  }
}
