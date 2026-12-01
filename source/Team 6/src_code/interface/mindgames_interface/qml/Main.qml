import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15

ApplicationWindow {
    id: window
    width: 1100
    height: 760
    minimumWidth: 760
    minimumHeight: 600
    visible: true
    title: "Mind-Games · Team 6 EEG Interface"
    color: "#10151d"

    property color panelColor: "#19212c"
    property color mutedColor: "#a7b2c1"
    property color accentColor: "#45d6b2"
    property string currentSection: "home"

    function openPage(page, section) {
        pageStack.push(page)
        currentSection = section
    }

    function returnHome() {
        if (pageStack.depth > 1)
            pageStack.pop()
        currentSection = "home"
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 24
        spacing: 14

        RowLayout {
            Layout.fillWidth: true
            spacing: 16

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Label {
                    text: "Mind-Games"
                    color: "#f4f7fb"
                    font.pixelSize: 28
                    font.bold: true
                }
                Label {
                    objectName: "sectionSubtitle"
                    text: window.currentSection === "home"
                        ? "Team 6 · EEG mini-games"
                        : window.currentSection.charAt(0).toUpperCase() + window.currentSection.slice(1)
                    color: mutedColor
                    font.pixelSize: 14
                }
            }

            Button {
                id: homeButton
                objectName: "homeButton"
                visible: window.currentSection !== "home"
                text: "← Home"
                onClicked: window.returnHome()
            }
        }

        StackView {
            id: pageStack
            objectName: "pageStack"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            initialItem: homePage
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 48
            radius: 10
            color: panelColor

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 14
                spacing: 8
                Label { text: "EEG"; color: accentColor; font.bold: true }
                Label {
                    objectName: "eegStatus"
                    Layout.fillWidth: true
                    text: eeg.status
                    color: "#f4f7fb"
                    elide: Text.ElideRight
                }
                Rectangle { width: 1; Layout.fillHeight: true; color: "#344252" }
                Label { text: "GAME"; color: accentColor; font.bold: true }
                Label {
                    objectName: "gameStatus"
                    Layout.fillWidth: true
                    text: games.status
                    color: "#f4f7fb"
                    elide: Text.ElideRight
                }
            }
        }
    }

    Component {
        id: homePage

        ScrollView {
            id: homeScreen
            objectName: "homePage"
            clip: true
            contentWidth: availableWidth

            ColumnLayout {
                width: homeScreen.availableWidth
                spacing: 22

                Item { Layout.preferredHeight: 8 }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 6
                    Label {
                        text: "What would you like to do?"
                        color: "#f4f7fb"
                        font.pixelSize: 26
                        font.bold: true
                    }
                    Label {
                        text: "Choose a section to get started."
                        color: mutedColor
                        font.pixelSize: 15
                    }
                }

                ColumnLayout {
                    id: homeSectionOptions
                    objectName: "homeSectionOptions"
                    Layout.fillWidth: true
                    spacing: 14

                    Button {
                        id: playSectionButton
                        objectName: "playSectionButton"
                        text: "Play"
                        Layout.fillWidth: true
                        Layout.preferredHeight: 132
                        background: Rectangle {
                            radius: 16
                            color: playSectionButton.down ? "#243847"
                                  : playSectionButton.hovered ? "#202d3a" : panelColor
                            border.color: playSectionButton.hovered ? accentColor : "#344252"
                        }
                        contentItem: ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 20
                            spacing: 12
                            Label {
                                text: "▶"
                                color: accentColor
                                font.pixelSize: 30
                            }
                            Label {
                                text: "Play"
                                color: "#f4f7fb"
                                font.pixelSize: 21
                                font.bold: true
                            }
                            Label {
                                text: "Choose and launch a mini-game."
                                color: mutedColor
                                font.pixelSize: 14
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }
                        }
                        onClicked: window.openPage(playPage, "play")
                    }

                    Button {
                        id: connectSectionButton
                        objectName: "connectSectionButton"
                        text: "Connect"
                        Layout.fillWidth: true
                        Layout.preferredHeight: 132
                        background: Rectangle {
                            radius: 16
                            color: connectSectionButton.down ? "#243847"
                                  : connectSectionButton.hovered ? "#202d3a" : panelColor
                            border.color: connectSectionButton.hovered ? accentColor : "#344252"
                        }
                        contentItem: ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 20
                            spacing: 12
                            Label {
                                text: "⌁"
                                color: accentColor
                                font.pixelSize: 30
                            }
                            Label {
                                text: "Connect"
                                color: "#f4f7fb"
                                font.pixelSize: 21
                                font.bold: true
                            }
                            Label {
                                text: "Select an EEG source or replay a recording."
                                color: mutedColor
                                font.pixelSize: 14
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }
                        }
                        onClicked: window.openPage(connectPage, "connect")
                    }

                    Button {
                        id: reviewSectionButton
                        objectName: "reviewSectionButton"
                        text: "Review"
                        Layout.fillWidth: true
                        Layout.preferredHeight: 132
                        background: Rectangle {
                            radius: 16
                            color: reviewSectionButton.down ? "#243847"
                                  : reviewSectionButton.hovered ? "#202d3a" : panelColor
                            border.color: reviewSectionButton.hovered ? accentColor : "#344252"
                        }
                        contentItem: ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 20
                            spacing: 12
                            Label {
                                text: "⌕"
                                color: accentColor
                                font.pixelSize: 30
                            }
                            Label {
                                text: "Review"
                                color: "#f4f7fb"
                                font.pixelSize: 21
                                font.bold: true
                            }
                            Label {
                                text: "Inspect the stream and signal summaries."
                                color: mutedColor
                                font.pixelSize: 14
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }
                        }
                        onClicked: window.openPage(reviewPage, "review")
                    }
                }
            }
        }
    }

    Component {
        id: playPage

        Item {
            id: playScreen
            objectName: "playPage"

            ColumnLayout {
                anchors.fill: parent
                spacing: 14

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 5
                    Label {
                        text: "Choose a game"
                        color: "#f4f7fb"
                        font.pixelSize: 23
                        font.bold: true
                    }
                    Label {
                        text: "Hover over a banner, then click anywhere on it to launch."
                        color: mutedColor
                        wrapMode: Text.Wrap
                    }
                }

                RowLayout {
                    id: gameBannerRow
                    objectName: "gameBannerRow"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: 12
                    visible: games.availableGames.length > 0

                    Repeater {
                        id: gameBannerRepeater
                        objectName: "gameBannerRepeater"
                        model: games.availableGames
                        delegate: Button {
                            id: gameBanner
                            objectName: "gameBanner_" + modelData.id
                            property string gameId: modelData.id
                            text: modelData.name
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.minimumWidth: 0
                            Layout.preferredWidth: 1
                            hoverEnabled: true
                            enabled: !games.running

                            background: Rectangle {
                                radius: 16
                                color: gameBanner.down ? "#243847"
                                      : gameBanner.hovered ? "#202d3a" : panelColor
                                border.width: gameBanner.hovered ? 2 : 1
                                border.color: gameBanner.hovered ? accentColor : "#344252"
                            }

                            contentItem: ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: 22
                                spacing: 14
                                Label {
                                    text: "MINI-GAME"
                                    color: accentColor
                                    font.pixelSize: 11
                                    font.bold: true
                                }
                                Item { Layout.fillHeight: true }
                                Label {
                                    Layout.fillWidth: true
                                    text: gameBanner.text
                                    color: "#f4f7fb"
                                    font.pixelSize: 28
                                    font.bold: true
                                    wrapMode: Text.Wrap
                                }
                                Rectangle {
                                    objectName: "launchPrompt_" + gameBanner.gameId
                                    Layout.fillWidth: true
                                    implicitHeight: 52
                                    radius: 10
                                    color: accentColor
                                    opacity: gameBanner.hovered && gameBanner.enabled ? 1 : 0
                                    Label {
                                        anchors.centerIn: parent
                                        text: "Launch"
                                        color: "#10151d"
                                        font.pixelSize: 16
                                        font.bold: true
                                    }
                                }
                            }

                            onClicked: games.launchGame(gameId)
                        }
                    }

                }

                Label {
                    objectName: "noGamesMessage"
                    visible: games.availableGames.length === 0
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    text: "No games are available yet."
                    color: mutedColor
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }

                Label {
                    Layout.fillWidth: true
                    text: "EEG controls remain neutral unless a validated task action is configured."
                    color: mutedColor
                    wrapMode: Text.Wrap
                }
            }
        }
    }

    Component {
        id: connectPage

        ScrollView {
            id: connectScreen
            objectName: "connectPage"
            clip: true
            contentWidth: availableWidth

            ColumnLayout {
                width: connectScreen.availableWidth
                spacing: 14

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 5
                    Label {
                        text: "Choose an EEG source"
                        color: "#f4f7fb"
                        font.pixelSize: 23
                        font.bold: true
                    }
                    Label {
                        text: "Connect a device or stream, or use a CSV replay."
                        color: mutedColor
                        wrapMode: Text.Wrap
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 196
                        radius: 14
                        color: panelColor
                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 10
                            Label { text: "CSV REPLAY"; color: accentColor; font.bold: true }
                            Label {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                text: "Play a recording as a software-only source."
                                color: mutedColor
                                wrapMode: Text.Wrap
                            }
                            Button {
                                objectName: "replayButton"
                                text: "Choose CSV replay"
                                onClicked: eeg.openReplay()
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 196
                        radius: 14
                        color: panelColor
                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 10
                            Label { text: "LAB STREAMING LAYER"; color: accentColor; font.bold: true }
                            TextField {
                                id: lslName
                                objectName: "lslName"
                                Layout.fillWidth: true
                                placeholderText: "Optional exact stream name"
                                color: "#f4f7fb"
                                placeholderTextColor: mutedColor
                                background: Rectangle {
                                    color: "#10151d"
                                    radius: 7
                                    border.color: "#344252"
                                }
                                onAccepted: eeg.connectLsl(text)
                            }
                            Button {
                                objectName: "connectLslButton"
                                text: "Connect LSL"
                                onClicked: eeg.connectLsl(lslName.text)
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 196
                        radius: 14
                        color: panelColor
                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 8
                            Label { text: "BRAINFLOW DEVICE"; color: accentColor; font.bold: true }
                            TextField {
                                id: brainFlowBoardId
                                objectName: "brainFlowBoardId"
                                Layout.fillWidth: true
                                placeholderText: "Board ID (-1 = synthetic)"
                                color: "#f4f7fb"
                                placeholderTextColor: mutedColor
                                background: Rectangle {
                                    color: "#10151d"
                                    radius: 7
                                    border.color: "#344252"
                                }
                            }
                            TextField {
                                id: brainFlowSerialPort
                                objectName: "brainFlowSerialPort"
                                Layout.fillWidth: true
                                placeholderText: "Optional serial port"
                                color: "#f4f7fb"
                                placeholderTextColor: mutedColor
                                background: Rectangle {
                                    color: "#10151d"
                                    radius: 7
                                    border.color: "#344252"
                                }
                            }
                            Button {
                                objectName: "connectBrainFlowButton"
                                text: "Connect BrainFlow"
                                onClicked: eeg.connectBrainFlow(
                                    brainFlowBoardId.text,
                                    brainFlowSerialPort.text
                                )
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: recordingControls.implicitHeight + 36
                    radius: 14
                    color: panelColor

                    ColumnLayout {
                        id: recordingControls
                        anchors.fill: parent
                        anchors.margins: 16
                        spacing: 9

                        Label {
                            text: "OPTIONAL RECORDING"
                            color: accentColor
                            font.bold: true
                        }
                        Label {
                            Layout.fillWidth: true
                            text: "Raw samples stay off by default. Choose a new local CSV and confirm consent before recording."
                            color: mutedColor
                            wrapMode: Text.Wrap
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Button {
                                objectName: "chooseRecordingPathButton"
                                text: "Choose raw CSV"
                                enabled: !eeg.acquisitionRunning
                                onClicked: eeg.chooseRawRecordingPath()
                            }
                            Label {
                                Layout.fillWidth: true
                                text: eeg.rawRecordingPathText
                                color: mutedColor
                                elide: Text.ElideMiddle
                            }
                            CheckBox {
                                id: rawRecordingConsent
                                objectName: "rawRecordingConsent"
                                text: "All participants consented"
                                checked: eeg.rawRecordingConsent
                                enabled: !eeg.acquisitionRunning
                                onToggled: eeg.setRawRecordingConsent(checked)
                            }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            TextField {
                                id: eventMarkerLabel
                                objectName: "eventMarkerLabel"
                                Layout.fillWidth: true
                                placeholderText: "Optional event label (e.g. cue_a)"
                                color: "#f4f7fb"
                                placeholderTextColor: mutedColor
                                background: Rectangle {
                                    color: "#10151d"
                                    radius: 7
                                    border.color: "#344252"
                                }
                            }
                            Button {
                                objectName: "markEventButton"
                                text: "Mark event"
                                enabled: eeg.canMarkEvent && eventMarkerLabel.text.trim().length > 0
                                onClicked: eeg.markEvent(eventMarkerLabel.text)
                            }
                        }
                        Label {
                            Layout.fillWidth: true
                            text: "Markers are operator annotations at the latest source-sample timestamp, not verified task labels."
                            color: mutedColor
                            font.pixelSize: 11
                            wrapMode: Text.Wrap
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Button {
                                objectName: "stopEegButton"
                                text: "Stop EEG"
                                enabled: eeg.acquisitionRunning
                                onClicked: eeg.stop()
                            }
                            Label {
                                Layout.fillWidth: true
                                text: "Stop acquisition before changing the recording destination or consent."
                                color: mutedColor
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    Connections {
                        target: eeg
                        function onSnapshotChanged() {
                            if (rawRecordingConsent.checked !== eeg.rawRecordingConsent)
                                rawRecordingConsent.checked = eeg.rawRecordingConsent
                        }
                    }
                }
            }
        }
    }

    Component {
        id: reviewPage

        ScrollView {
            id: reviewScreen
            objectName: "reviewPage"
            clip: true
            contentWidth: availableWidth

            ColumnLayout {
                width: reviewScreen.availableWidth
                spacing: 12

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 5
                    Label {
                        text: "Signal review"
                        color: "#f4f7fb"
                        font.pixelSize: 23
                        font.bold: true
                    }
                    Label {
                        text: "Review stream measurements without interpreting them as focus or electrode quality."
                        color: mutedColor
                        wrapMode: Text.Wrap
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10
                    Repeater {
                        model: [
                            { title: "SOURCE", value: eeg.sourceName },
                            { title: "SAMPLE RATE", value: eeg.sampleRateText },
                            { title: "CHANNELS", value: eeg.channelCountText },
                            { title: "SAMPLES", value: eeg.sampleCountText }
                        ]
                        delegate: Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 72
                            radius: 10
                            color: panelColor
                            Column {
                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.leftMargin: 13
                                spacing: 5
                                Label {
                                    text: modelData.title
                                    color: mutedColor
                                    font.pixelSize: 10
                                    font.bold: true
                                }
                                Label {
                                    text: modelData.value
                                    color: "#f4f7fb"
                                    font.pixelSize: 16
                                    elide: Text.ElideRight
                                    width: parent.parent.width - 26
                                }
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 250
                    radius: 12
                    color: panelColor
                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 14
                        spacing: 8
                        RowLayout {
                            Layout.fillWidth: true
                            Label {
                                text: "Live waveform · channel 1"
                                color: "#f4f7fb"
                                font.pixelSize: 16
                                font.bold: true
                            }
                            Item { Layout.fillWidth: true }
                            Label { text: "raw stream units"; color: mutedColor; font.pixelSize: 11 }
                        }
                        Canvas {
                            id: waveform
                            objectName: "waveform"
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            onPaint: {
                                const ctx = getContext("2d")
                                ctx.clearRect(0, 0, width, height)
                                ctx.strokeStyle = "#344252"
                                ctx.lineWidth = 1
                                ctx.beginPath()
                                ctx.moveTo(0, height / 2)
                                ctx.lineTo(width, height / 2)
                                ctx.stroke()

                                const values = eeg.waveform
                                if (!values || values.length < 2)
                                    return
                                let minimum = values[0]
                                let maximum = values[0]
                                for (let i = 1; i < values.length; ++i) {
                                    minimum = Math.min(minimum, values[i])
                                    maximum = Math.max(maximum, values[i])
                                }
                                const span = Math.max(maximum - minimum, 1e-9)
                                ctx.strokeStyle = accentColor
                                ctx.lineWidth = 2
                                ctx.beginPath()
                                for (let i = 0; i < values.length; ++i) {
                                    const x = i * width / (values.length - 1)
                                    const y = height - ((values[i] - minimum) / span)
                                        * (height - 16) - 8
                                    if (i === 0) ctx.moveTo(x, y)
                                    else ctx.lineTo(x, y)
                                }
                                ctx.stroke()
                            }
                            Connections {
                                target: eeg
                                function onSnapshotChanged() { waveform.requestPaint() }
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 106
                        radius: 10
                        color: panelColor
                        Column {
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 5
                            Label {
                                text: "BAND POWER FEATURES"
                                color: mutedColor
                                font.pixelSize: 10
                                font.bold: true
                            }
                            Row {
                                spacing: 18
                                Label { text: "θ  " + eeg.thetaText; color: "#f4f7fb" }
                                Label { text: "α  " + eeg.alphaText; color: "#f4f7fb" }
                                Label { text: "β  " + eeg.betaText; color: "#f4f7fb" }
                            }
                            Label {
                                text: eeg.analysisStatus
                                color: mutedColor
                                font.pixelSize: 11
                                wrapMode: Text.Wrap
                            }
                        }
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 106
                        radius: 10
                        color: panelColor
                        Column {
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 5
                            Label {
                                text: "DATA STATUS"
                                color: mutedColor
                                font.pixelSize: 10
                                font.bold: true
                            }
                            Label {
                                text: eeg.qualityStatus
                                color: "#f4f7fb"
                                font.pixelSize: 13
                                wrapMode: Text.Wrap
                            }
                            Label {
                                text: "Only exact flatlines are warned; electrode contact and focus remain unassessed."
                                color: mutedColor
                                font.pixelSize: 11
                                wrapMode: Text.Wrap
                            }
                        }
                    }
                }
            }
        }
    }
}
