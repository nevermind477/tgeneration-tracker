import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "components"

// Task Analytics tab: all tasks of the parallel with solve %, visual difficulty bar,
// user score & rank per task, honest missing-data handling, and sorting controls.
Column {
  id: root

  property var service: null
  property string statusFilter: "all" // "all" | "solved" | "unsolved"
  property string searchQuery: ""

  readonly property color fg: Commons.Color.foreground
  readonly property color dimFg: Qt.rgba(fg.r, fg.g, fg.b, 0.62)
  readonly property color accent: Commons.Color.accent
  readonly property color urgent: Commons.Color.urgent

  readonly property var filteredTasks: {
    var all = root.service && Array.isArray(root.service.tasks) ? root.service.tasks : []
    var q = searchQuery.trim().toLowerCase()
    var out = []
    for (var i = 0; i < all.length; i++) {
      var t = all[i]
      if (statusFilter === "solved" && !t.is_solved) continue
      if (statusFilter === "unsolved" && t.is_solved) continue
      if (q !== "") {
        var hay = (t.short + " " + t.long + " " + t.contest_name).toLowerCase()
        if (hay.indexOf(q) === -1) continue
      }
      out.push(t)
    }
    return out
  }

  spacing: Style.space(10)

  // Controls bar: search, status filter, and sort selector
  Row {
    width: parent.width
    spacing: Style.space(8)

    TextField {
      id: searchBox
      width: Style.space(220)
      placeholderText: "Поиск задачи или контеста..."
      foreground: root.fg
      accent: root.accent
      onTextChanged: root.searchQuery = text
    }

    Row {
      spacing: Style.space(4)
      anchors.verticalCenter: parent.verticalCenter
      Button {
        text: "Все"
        selected: root.statusFilter === "all"
        bordered: true
        fontSize: Style.font.caption
        foreground: root.fg
        accent: root.accent
        onClicked: root.statusFilter = "all"
      }
      Button {
        text: "Решённые"
        selected: root.statusFilter === "solved"
        bordered: true
        fontSize: Style.font.caption
        foreground: root.fg
        accent: root.accent
        onClicked: root.statusFilter = "solved"
      }
      Button {
        text: "Нерешённые"
        selected: root.statusFilter === "unsolved"
        bordered: true
        fontSize: Style.font.caption
        foreground: root.fg
        accent: root.accent
        onClicked: root.statusFilter = "unsolved"
      }
    }

    Item { width: Style.space(6); height: 1 }

    Row {
      spacing: Style.space(4)
      anchors.verticalCenter: parent.verticalCenter
      Text {
        text: "Сортировка:"
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        color: root.dimFg
        anchors.verticalCenter: parent.verticalCenter
      }
      Repeater {
        model: [
          { id: "number", label: "№" },
          { id: "difficulty", label: "Сложность" },
          { id: "solve_pct", label: "% решивших" },
          { id: "user_score", label: "Мои баллы" }
        ]
        Button {
          required property var modelData
          readonly property bool isCur: root.service && root.service.taskSortBy === modelData.id
          text: modelData.label + (isCur ? (root.service.taskSortDesc ? " ↓" : " ↑") : "")
          selected: isCur
          bordered: true
          fontSize: Style.font.caption
          horizontalPadding: Style.space(6)
          foreground: root.fg
          accent: root.accent
          onClicked: {
            if (!root.service) return
            var nextDesc = isCur ? !root.service.taskSortDesc : (modelData.id === "solve_pct")
            root.service.setTaskSorting(modelData.id, nextDesc)
          }
        }
      }
    }
  }

  Text {
    text: "Показано задач: " + root.filteredTasks.length + " • Процент рассчитывается по участникам таблицы с подтверждёнными данными контеста."
    textFormat: Text.PlainText
    font.family: Style.font.family
    font.pixelSize: Style.font.caption
    color: root.dimFg
  }

  // Task list
  ListView {
    id: listView
    width: parent.width
    height: parent.height - Style.space(70)
    clip: true
    spacing: Style.space(6)
    boundsBehavior: Flickable.StopAtBounds
    model: root.filteredTasks

    delegate: BorderSurface {
      required property var modelData
      readonly property var t: modelData
      width: listView.width
      height: rowInner.implicitHeight + Style.space(16)
      radius: Style.cornerRadius
      color: Style.normalFillFor(root.fg, root.accent)
      borderSpec: Border.controlSpec("normal", root.fg, root.accent)

      Row {
        id: rowInner
        anchors.fill: parent
        anchors.margins: Style.space(8)
        spacing: Style.space(12)

        // Task index + short code badge
        BorderSurface {
          width: Style.space(56)
          height: Style.space(40)
          radius: Style.cornerRadius
          anchors.verticalCenter: parent.verticalCenter
          color: t.is_solved
            ? Style.selectedFillFor(root.fg, root.accent)
            : Style.normalFillFor(root.fg, root.accent)
          borderSpec: Border.controlSpec(t.is_solved ? "selected" : "normal", root.fg, root.accent)

          Column {
            anchors.centerIn: parent
            Text {
              anchors.horizontalCenter: parent.horizontalCenter
              text: "#" + t.global_index + " " + t.short
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
              color: t.is_solved ? root.accent : root.fg
            }
            Text {
              anchors.horizontalCenter: parent.horizontalCenter
              text: t.status_label
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Math.max(9, Style.font.caption - 1)
              color: t.is_solved ? root.accent : (t.status === "no_data" ? root.dimFg : root.urgent)
            }
          }
        }

        // Title + contest + metadata
        Column {
          width: parent.width - Style.space(56) - Style.space(220) - Style.space(150) - Style.space(36)
          anchors.verticalCenter: parent.verticalCenter
          spacing: Style.space(2)

          Text {
            width: parent.width
            elide: Text.ElideRight
            text: t.long
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.body
            font.bold: true
            color: root.fg
          }
          Text {
            width: parent.width
            elide: Text.ElideRight
            text: t.contest_name + (t.lesson_date ? (" • " + t.lesson_date) : "")
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            color: root.dimFg
          }
        }

        // Difficulty bar + solve percentage
        Column {
          width: Style.space(220)
          anchors.verticalCenter: parent.verticalCenter
          spacing: Style.space(4)

          Row {
            width: parent.width
            Text {
              width: parent.width - diffLbl.width
              text: "Решили: " + t.solved_pct + "% (" + t.solved_count + "/" + t.participants_with_data + ")"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              color: root.fg
            }
            Text {
              id: diffLbl
              text: t.difficulty_label
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
              color: t.difficulty >= 70 ? root.urgent : (t.difficulty >= 40 ? root.fg : root.accent)
            }
          }

          // Visual difficulty gauge (longer & hotter = harder)
          Rectangle {
            width: parent.width
            height: Style.space(6)
            radius: 3
            color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.12)

            Rectangle {
              width: Math.max(4, parent.width * Math.min(1, Math.max(0, Number(t.difficulty || 0) / 100.0)))
              height: parent.height
              radius: 3
              color: t.difficulty >= 70 ? root.urgent : root.accent
            }
          }
        }

        // User score & task rank
        Column {
          width: Style.space(150)
          anchors.verticalCenter: parent.verticalCenter
          spacing: Style.space(2)

          Text {
            width: parent.width
            horizontalAlignment: Text.AlignRight
            text: t.has_data
              ? ("Мой результат: " + t.user_score + "/" + t.max_score)
              : "Нет данных"
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
            font.bold: true
            color: t.is_solved ? root.accent : root.fg
          }
          Text {
            width: parent.width
            horizontalAlignment: Text.AlignRight
            text: "Место по задаче: #" + t.user_task_rank
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            color: root.dimFg
          }
        }
      }
    }
  }
}
