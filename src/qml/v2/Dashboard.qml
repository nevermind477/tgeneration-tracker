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
  color: Commons.Color.background
  implicitWidth: 980
  implicitHeight: 660
  minimumSize: Qt.size(620, 440)
  visible: false

  readonly property color fg: Commons.Color.foreground
  readonly property color dimFg: Qt.rgba(fg.r, fg.g, fg.b, 0.62)
  readonly property color accent: Commons.Color.accent
  readonly property color urgent: Commons.Color.urgent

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
            ? Commons.Color.accent : Util.alpha(Commons.Color.foreground, 0.08)
          border.width: 1
          border.color: Util.alpha(Commons.Color.foreground, 0.16)
          Text {
            id: tabText
            anchors.centerIn: parent
            text: modelData.label
            color: win.activeTab === modelData.id
              ? Commons.Color.background : win.fg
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
      color: Commons.Color.muted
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
              Layout.preferredHeight: Style.space(62)
              label: "МЕСТО"
              value: win.service && win.service.personal.place
                ? "#" + win.service.personal.place : "#—"
            }
            Kpi {
              Layout.fillWidth: true
              Layout.preferredHeight: Style.space(62)
              label: "БАЛЛЫ"
              value: win.service && win.service.personal.score !== undefined
                ? String(win.service.personal.score) : "—"
            }
            Kpi {
              Layout.fillWidth: true
              Layout.preferredHeight: Style.space(62)
              label: "ВИНСТРИК"
              value: win.service && win.service.streak.current !== undefined
                ? win.service.streak.current + " дн." : "0 дн."
              valueColor: win.accent
            }
            Kpi {
              Layout.fillWidth: true
              Layout.preferredHeight: Style.space(62)
              label: "ЗАДАЧ"
              value: win.service && win.service.streak.total_solved !== undefined
                ? String(win.service.streak.total_solved) : "0"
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
              model: win.service ? win.service.deadlines.slice(0, 5) : []
              Rectangle {
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredHeight: Style.space(34)
                radius: Style.cornerRadius
                color: Util.alpha(Commons.Color.foreground, 0.08)
                border.width: 1
                border.color: win.service.isDeadlineUrgent(modelData)
                  ? win.urgent : Commons.Color.muted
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
          spacing: Style.space(6)
          Text {
            text: "АКТИВНОСТЬ ЗА 30 ДНЕЙ"
            color: win.dimFg
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
          }
          Repeater {
            model: win.service ? win.service.activity : []
            RowLayout {
              required property var modelData
              Layout.fillWidth: true
              Layout.preferredHeight: Style.space(24)
              Text {
                Layout.preferredWidth: Style.space(96)
                text: modelData.date
                color: win.dimFg
                font.family: Style.font.family
                font.pixelSize: Style.font.bodySmall
              }
              Rectangle {
                Layout.preferredWidth: Math.max(4, Math.min(420, modelData.solved * 28))
                Layout.preferredHeight: Style.space(14)
                radius: Style.cornerRadius
                color: win.accent
                opacity: modelData.solved > 0 ? 0.85 : 0.2
              }
              Text {
                text: modelData.solved + " solved / " + modelData.attempts + " attempts"
                color: win.fg
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
              }
              Item { Layout.fillWidth: true }
            }
          }
          Text {
            visible: !win.service || win.service.activity.length === 0
            text: "нет данных — выполни `tgen sync`"
            color: win.dimFg
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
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
              color: Util.alpha(Commons.Color.foreground, 0.08)
              border.width: 1
              border.color: win.service.isDeadlineUrgent(modelData)
                ? win.urgent : Commons.Color.muted
              Text {
                anchors.left: parent.left
                anchors.leftMargin: Style.space(10)
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.contest_id + " • " + modelData.title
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
              color: Util.alpha(Commons.Color.foreground, 0.08)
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
