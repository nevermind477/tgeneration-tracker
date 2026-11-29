import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "components"

// Compact bar popup controller + KeyboardPanel card: shows initial setup /
// student confirmation or the concise T-Generation Tracker overview.
Item {
  id: root
  visible: false

  property QtObject bar: null
  property var anchorItem: null
  property var hostWidget: null
  property var settings: ({})
  property var service: null
  property var expandedWindow: null

  property bool _open: false
  property bool popoutSwitchClosing: false
  property bool setupMode: false
  property string setupCourse: "c2026"
  property string setupFilter: "c2026"
  property var pendingConfirm: null

  readonly property bool opened: _open
  readonly property color fg: Commons.Color.popups.text
  readonly property color dimFg: Qt.rgba(fg.r, fg.g, fg.b, 0.62)
  readonly property color accent: Commons.Color.accent
  readonly property color urgent: Commons.Color.urgent

  readonly property bool showingSetup: setupMode
    || (service && (service.setupRequired || (!service.studentFound && !service.loading && service.ready)))

  function open() {
    if (service) {
      setupCourse = service.settings && service.settings.course_id ? service.settings.course_id : "c2026"
      setupFilter = service.settings && service.settings.filter_tag ? service.settings.filter_tag : setupCourse
      if (service.settings && service.settings.student_name && nameField.text === "")
        nameField.text = service.settings.student_name
    }
    _open = true
  }

  function close() {
    _open = false
    setupMode = false
    pendingConfirm = null
  }

  function closeForPopoutSwitch() {
    popoutSwitchClosing = true
    close()
    Qt.callLater(function() { popoutSwitchClosing = false })
  }

  function toggle() {
    if (_open) close()
    else open()
  }

  function openExpanded(tabName, dateStr) {
    close()
    if (expandedWindow) expandedWindow.showTab(tabName || "overview", dateStr || "")
  }

  function triggerSearch() {
    if (!service) return
    pendingConfirm = null
    service.searchStudent(setupCourse, setupFilter || setupCourse, nameField.text, false)
  }

  Connections {
    target: root.service
    function onSearchCompleted(ok, err) {
      if (!ok || !root.service) return
      var m = root.service.searchMatches || []
      if (m.length === 1 && m[0].confidence >= 95) {
        root.pendingConfirm = m[0]
      }
    }
    function onActionCompleted(kind, ok, msg) {
      if (kind === "confirm" && ok) {
        root.setupMode = false
        root.pendingConfirm = null
      }
    }
  }

  KeyboardPanel {
    id: card
    anchorItem: root.anchorItem
    bar: root.bar
    owner: root.hostWidget || root
    open: root._open
    padding: Style.spacing.popupPadding
    contentWidth: fittedContentWidth(Style.space(376))
    contentHeight: fittedContentHeight(contentCol.implicitHeight, Style.space(620))
    focusTarget: root.showingSetup ? nameField : panelKeys

    Item {
      id: panelKeys
      anchors.fill: parent
      Keys.onEscapePressed: root.close()
    }

    Column {
      id: contentCol
      width: parent.width
      spacing: Style.space(10)

      // Header
      Row {
        width: parent.width
        spacing: Style.space(8)

        Text {
          width: parent.width - headerActions.width - Style.space(8)
          anchors.verticalCenter: parent.verticalCenter
          text: root.showingSetup ? "T-GENERATION • НАСТРОЙКА" : "T-GENERATION TRACKER"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.accent
          elide: Text.ElideRight
        }

        Row {
          id: headerActions
          spacing: Style.space(4)

          Button {
            text: root.service && root.service.loading ? "…" : "↻"
            tooltipText: "Обновить данные"
            horizontalPadding: Style.space(7)
            verticalPadding: Style.space(3)
            fontSize: Style.font.bodySmall
            onClicked: if (root.service) root.service.refresh(true)
          }

          Button {
            visible: !root.showingSetup && root.service && root.service.studentFound
            text: "⚙"
            tooltipText: "Сменить ученика / параллель"
            horizontalPadding: Style.space(7)
            verticalPadding: Style.space(3)
            fontSize: Style.font.bodySmall
            onClicked: {
              root.pendingConfirm = null
              root.setupMode = true
              Qt.callLater(function() { nameField.forceActiveFocus() })
            }
          }

          Button {
            visible: !root.showingSetup && root.service && root.service.studentFound
            text: "↗"
            tooltipText: "Открыть подробную статистику"
            horizontalPadding: Style.space(7)
            verticalPadding: Style.space(3)
            fontSize: Style.font.bodySmall
            onClicked: root.openExpanded("overview", "")
          }
        }
      }

      PanelSeparator { foreground: root.fg }

      // ------------------------------------------------------------------ SETUP VIEW
      Column {
        id: setupView
        visible: root.showingSetup
        width: parent.width
        spacing: Style.space(8)

        Text {
          width: parent.width
          text: "Введите ФИО и выберите учебную параллель на AlgoCourses (без логина и пароля)."
          textFormat: Text.PlainText
          wrapMode: Text.WordWrap
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          color: root.dimFg
        }

        Column {
          width: parent.width
          spacing: Style.space(4)

          Text {
            text: "ФИО ученика"
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
            color: root.dimFg
          }

          TextField {
            id: nameField
            width: parent.width
            placeholderText: "Например: Тимофей Вилков"
            foreground: root.fg
            accent: root.accent
            onAccepted: root.triggerSearch()
          }
        }

        Dropdown {
          id: courseDropdown
          width: parent.width
          label: "Учебная параллель"
          value: root.setupCourse
          foreground: root.fg
          background: Commons.Color.popups.background
          accent: root.accent
          options: {
            var list = root.service && Array.isArray(root.service.courses) ? root.service.courses : []
            var out = []
            for (var i = 0; i < list.length; i++)
              out.push({ value: list[i].id, label: list[i].name + " (" + list[i].id + ")" })
            return out
          }
          onChanged: function(val) {
            root.setupCourse = val
            root.setupFilter = val
            root.pendingConfirm = null
            if (root.service) root.service.searchFilters = []
          }
        }

        Dropdown {
          visible: root.service && Array.isArray(root.service.searchFilters) && root.service.searchFilters.length > 1
          width: parent.width
          label: "Группа / город (опционально)"
          value: root.setupFilter
          foreground: root.fg
          background: Commons.Color.popups.background
          accent: root.accent
          options: {
            var flt = root.service && Array.isArray(root.service.searchFilters) ? root.service.searchFilters : []
            var out = []
            for (var i = 0; i < flt.length; i++)
              out.push({ value: flt[i].tag, label: flt[i].name })
            return out
          }
          onChanged: function(val) {
            root.setupFilter = val
            root.triggerSearch()
          }
        }

        Row {
          width: parent.width
          spacing: Style.space(8)

          Button {
            text: root.service && root.service.searching ? "Поиск..." : "Найти в таблице"
            bordered: true
            accent: root.accent
            foreground: root.fg
            onClicked: root.triggerSearch()
          }

          Button {
            visible: root.setupMode && root.service && root.service.studentFound
            text: "Отмена"
            foreground: root.fg
            onClicked: {
              root.setupMode = false
              root.pendingConfirm = null
            }
          }
        }

        Text {
          visible: root.service && (root.service.searchError !== "" || (!root.service.studentFound && root.service.errorMessage !== ""))
          width: parent.width
          wrapMode: Text.WordWrap
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.urgent
          text: root.service ? (root.service.searchError || root.service.errorMessage) : ""
        }

        StatCard {
          visible: root.pendingConfirm !== null
          width: parent.width
          fillColor: Style.selectedFillFor(root.fg, root.accent)

          Text {
            text: "Подтвердите найденную запись:"
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            color: root.accent
            font.bold: true
          }
          Text {
            width: parent.width
            text: root.pendingConfirm ? root.pendingConfirm.name : ""
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.subtitle
            font.bold: true
            color: root.fg
            elide: Text.ElideRight
          }
          Text {
            text: root.pendingConfirm
              ? ("Место: #" + root.pendingConfirm.place + "  •  Баллы: " + root.pendingConfirm.score + "  •  Решено: " + root.pendingConfirm.total_solved)
              : ""
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
            color: root.dimFg
          }
          Row {
            spacing: Style.space(8)
            Button {
              text: root.service && root.service.saving ? "Сохранение..." : "Подтвердить"
              selected: true
              bordered: true
              accent: root.accent
              foreground: root.fg
              onClicked: {
                if (root.service && root.pendingConfirm)
                  root.service.confirmStudent(root.setupCourse, root.setupFilter || root.setupCourse, root.pendingConfirm.name)
              }
            }
            Button {
              text: "Выбрать другого"
              foreground: root.fg
              onClicked: root.pendingConfirm = null
            }
          }
        }

        Column {
          visible: root.pendingConfirm === null && root.service && root.service.searchMatches.length > 0
          width: parent.width
          spacing: Style.space(4)

          Text {
            text: "Найдено совпадений: " + (root.service ? root.service.searchMatches.length : 0)
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            color: root.dimFg
          }

          Flickable {
            width: parent.width
            height: Math.min(Style.space(180), matchCol.implicitHeight)
            contentHeight: matchCol.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            Column {
              id: matchCol
              width: parent.width
              spacing: Style.space(4)

              Repeater {
                model: root.service ? root.service.searchMatches : []
                Button {
                  required property var modelData
                  width: matchCol.width
                  leftAlign: true
                  bordered: true
                  foreground: root.fg
                  accent: root.accent
                  text: modelData.name + "  (#" + modelData.place + ", " + modelData.score + " б.)"
                  onClicked: root.pendingConfirm = modelData
                }
              }
            }
          }
        }

        Text {
          visible: root.pendingConfirm === null && root.service && !root.service.searching && root.service.searchMatches.length === 0 && nameField.text.trim() !== "" && root.service.searchTotalParticipants > 0 && root.service.searchError === ""
          width: parent.width
          wrapMode: Text.WordWrap
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          color: root.dimFg
          text: "Совпадений не найдено среди " + (root.service ? root.service.searchTotalParticipants : 0) + " участников. Проверьте написание или параллель."
        }
      }

      // ------------------------------------------------------------------ LOADING / ERROR PLACEHOLDER
      Column {
        visible: !root.showingSetup && (!root.service || !root.service.studentFound)
        width: parent.width
        spacing: Style.space(8)

        Text {
          width: parent.width
          wrapMode: Text.WordWrap
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          color: root.fg
          text: root.service && root.service.loading
            ? "Загрузка таблицы AlgoCourses..."
            : (root.service && root.service.errorMessage !== "" ? root.service.errorMessage : "Данные ещё не загружены")
        }

        Row {
          spacing: Style.space(8)
          Button {
            text: "Повторить"
            bordered: true
            foreground: root.fg
            onClicked: if (root.service) root.service.refresh(true)
          }
          Button {
            text: "Настройка"
            foreground: root.fg
            onClicked: root.setupMode = true
          }
        }
      }

      // ------------------------------------------------------------------ MAIN COMPACT DASHBOARD
      Column {
        id: dashboardView
        visible: !root.showingSetup && root.service && root.service.studentFound
        width: parent.width
        spacing: Style.space(10)

        Column {
          width: parent.width
          spacing: Style.space(2)

          Text {
            width: parent.width
            text: root.service && root.service.personal.name ? root.service.personal.name : ""
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.title
            font.bold: true
            color: root.fg
            elide: Text.ElideRight
          }

          Row {
            width: parent.width
            spacing: Style.space(6)
            Text {
              text: root.service && root.service.meta.course_name ? root.service.meta.course_name : ""
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.bodySmall
              color: root.dimFg
            }
            Text {
              visible: root.service && root.service.offline
              text: "• ОФЛАЙН (кэш)"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
              color: root.urgent
            }
          }
        }

        Row {
          width: parent.width
          spacing: Style.space(8)

          StatCard {
            width: (parent.width - Style.space(8)) / 2
            Text {
              text: "МЕСТО"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
              color: root.dimFg
            }
            Text {
              text: root.service && root.service.personal.place
                ? ("#" + root.service.personal.place + " / " + root.service.personal.total_participants)
                : "#—"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.heading
              font.bold: true
              color: root.fg
            }
          }

          StatCard {
            width: (parent.width - Style.space(8)) / 2
            Text {
              text: "БАЛЛЫ"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
              color: root.dimFg
            }
            Text {
              text: root.service && root.service.personal.official_score !== undefined
                ? String(root.service.personal.official_score)
                : "0"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.heading
              font.bold: true
              color: root.accent
            }
          }
        }

        Row {
          width: parent.width
          spacing: Style.space(8)

          StatCard {
            width: (parent.width - Style.space(8)) / 2
            Text {
              text: "🔥 ВИНСТРИК"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
              color: root.dimFg
            }
            Text {
              readonly property int cur: root.service && root.service.streak.current_streak !== undefined
                ? Number(root.service.streak.current_streak) : 0
              text: cur + " дн."
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.title
              font.bold: true
              color: cur > 0 ? root.accent : root.fg
            }
            Text {
              readonly property int mx: root.service && root.service.streak.max_streak !== undefined
                ? Number(root.service.streak.max_streak) : 0
              text: "Рекорд: " + mx + " дн."
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              color: root.dimFg
            }
          }

          StatCard {
            width: (parent.width - Style.space(8)) / 2
            Text {
              text: "РЕШЕНО ЗАДАЧ"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
              color: root.dimFg
            }
            Text {
              readonly property int tot: root.service && root.service.personal.total_solved !== undefined
                ? Number(root.service.personal.total_solved) : 0
              text: tot + " задач"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.title
              font.bold: true
              color: root.fg
            }
            Text {
              readonly property int inC: root.service && root.service.personal.in_contest_solved !== undefined
                ? Number(root.service.personal.in_contest_solved) : 0
              readonly property int upC: root.service && root.service.personal.upsolving_solved !== undefined
                ? Number(root.service.personal.upsolving_solved) : 0
              text: upC > 0 ? (inC + " тур + " + upC + " дор.") : ("из " + (root.service && root.service.personal.total_problems ? root.service.personal.total_problems : 0))
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              color: root.dimFg
            }
          }
        }

        StatCard {
          width: parent.width

          Row {
            width: parent.width
            Text {
              width: parent.width - histLbl.width
              text: "АКТИВНОСТЬ"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
              color: root.dimFg
            }
            Text {
              id: histLbl
              text: root.service && root.service.meta.history_start_date
                ? ("с " + root.service.meta.history_start_date) : ""
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              color: root.dimFg
            }
          }

          HeatmapGrid {
            width: parent.width
            compact: true
            heatmapData: root.service ? root.service.heatmap : ({})
            onOpenFullRequested: function(dateStr) {
              root.openExpanded("activity", dateStr)
            }
          }
        }

        Row {
          width: parent.width
          spacing: Style.space(6)

          Button {
            width: (parent.width - Style.space(18)) / 4
            text: "Обзор"
            bordered: true
            foreground: root.fg
            fontSize: Style.font.caption
            horizontalPadding: Style.space(4)
            onClicked: root.openExpanded("overview", "")
          }
          Button {
            width: (parent.width - Style.space(18)) / 4
            text: "Задачи"
            bordered: true
            foreground: root.fg
            fontSize: Style.font.caption
            horizontalPadding: Style.space(4)
            onClicked: root.openExpanded("tasks", "")
          }
          Button {
            width: (parent.width - Style.space(18)) / 4
            text: "Рейтинг"
            bordered: true
            foreground: root.fg
            fontSize: Style.font.caption
            horizontalPadding: Style.space(4)
            onClicked: root.openExpanded("leaderboard", "")
          }
          Button {
            width: (parent.width - Style.space(18)) / 4
            text: "Настр."
            bordered: true
            foreground: root.fg
            fontSize: Style.font.caption
            horizontalPadding: Style.space(4)
            onClicked: root.openExpanded("settings", "")
          }
        }

        Row {
          width: parent.width
          Text {
            width: parent.width - fullLink.width
            anchors.verticalCenter: parent.verticalCenter
            text: "Обновлено: " + (root.service ? root.service.updatedAtHhmm : "--:--")
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            color: root.dimFg
          }
          Button {
            id: fullLink
            text: "Подробно →"
            horizontalPadding: Style.space(8)
            verticalPadding: Style.space(3)
            fontSize: Style.font.caption
            accent: root.accent
            foreground: root.fg
            onClicked: root.openExpanded("overview", "")
          }
        }
      }
    }
  }
}
