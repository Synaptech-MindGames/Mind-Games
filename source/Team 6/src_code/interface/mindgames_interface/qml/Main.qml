import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15

ApplicationWindow {
    id: window
    width: 1100
    height: 760
    minimumWidth: 820
    minimumHeight: 620
    visible: true
    title: "Mind-Games · Team 6 EEG Interface"
    color: "#10151d"

    property color panelColor: "#19212c"
    property color mutedColor: "#a7b2c1"
    property color accentColor: "#45d6b2"

    Connections {
        target: eeg
        function onSnapshotChanged() {
            if (rawRecordingConsent.checked !== eeg.rawRecordingConsent)
                rawRecordingConsent.checked = eeg.rawRecordingConsent
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 28
        spacing: 18

        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                Layout.fillWidth: true
                Label {
                    text: "Mind-Games"
                    color: "#f4f7fb"
                    font.pixelSize: 30
                    font.bold: true
                }
                Label {
                    text: "Team 6 · EEG interface and mini-game bridge"
                    color: mutedColor
                    font.pixelSize: 15
                }
            }
            Label {
                text: "PYTHON · PySide6 · BrainFlow / LSL"
                color: accentColor
                font.pixelSize: 12
                font.bold: true
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: controls.implicitHeight + 26
            radius: 12
            color: panelColor
            ColumnLayout {
                id: controls
                anchors.fill: parent
                anchors.margins: 13
                spacing: 10
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10
                    TextField {
                        id: lslName
                        Layout.fillWidth: true
                        placeholderText: "Optional exact LSL EEG stream name"
                        color: "#f4f7fb"
                        placeholderTextColor: mutedColor
                        background: Rectangle { color: "#10151d"; radius: 7; border.color: "#344252" }
                        onAccepted: eeg.connectLsl(text)
                    }
                    Button {
                        text: "Connect LSL"
                        onClicked: eeg.connectLsl(lslName.text)
                    }
                    Button {
                        text: "Replay CSV"
                        onClicked: eeg.openReplay()
                    }
                    Button {
                        text: "Stop EEG"
                        onClicked: eeg.stop()
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10
                    Button {
                        text: "Choose raw EEG CSV"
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
                        text: "I confirm every participant consented"
                        checked: eeg.rawRecordingConsent
                        enabled: !eeg.acquisitionRunning
                        onToggled: eeg.setRawRecordingConsent(checked)
                    }
                }
                Label {
                    Layout.fillWidth: true
                    text: "Raw samples are never saved by default. Consent enables a new local plaintext CSV; it is flushed per chunk and never overwrites an existing file."
                    color: mutedColor
                    font.pixelSize: 11
                    wrapMode: Text.Wrap
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10
                    TextField {
                        id: eventMarkerLabel
                        Layout.fillWidth: true
                        placeholderText: "Operator event label (e.g. cue_a, rest)"
                        color: "#f4f7fb"
                        placeholderTextColor: mutedColor
                        background: Rectangle { color: "#10151d"; radius: 7; border.color: "#344252" }
                    }
                    Button {
                        text: "Mark event"
                        enabled: eeg.canMarkEvent && eventMarkerLabel.text.trim().length > 0
                        onClicked: eeg.markEvent(eventMarkerLabel.text)
                    }
                }
                Label {
                    Layout.fillWidth: true
                    text: "Markers use the latest source-sample timestamp and are operator annotations, not verified task labels."
                    color: mutedColor
                    font.pixelSize: 11
                    wrapMode: Text.Wrap
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10
                    TextField {
                        id: brainFlowBoardId
                        Layout.preferredWidth: 190
                        placeholderText: "BrainFlow board ID (-1 = synthetic)"
                        color: "#f4f7fb"
                        placeholderTextColor: mutedColor
                        background: Rectangle { color: "#10151d"; radius: 7; border.color: "#344252" }
                    }
                    TextField {
                        id: brainFlowSerialPort
                        Layout.fillWidth: true
                        placeholderText: "Optional serial port (e.g. COM3)"
                        color: "#f4f7fb"
                        placeholderTextColor: mutedColor
                        background: Rectangle { color: "#10151d"; radius: 7; border.color: "#344252" }
                    }
                    Button {
                        text: "Connect BrainFlow"
                        onClicked: eeg.connectBrainFlow(brainFlowBoardId.text, brainFlowSerialPort.text)
                    }
                }
            }
        }

        Label {
            Layout.fillWidth: true
            text: eeg.status
            color: accentColor
            font.pixelSize: 14
            wrapMode: Text.Wrap
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            Repeater {
                model: [
                    { title: "SOURCE", value: eeg.sourceName },
                    { title: "SAMPLE RATE", value: eeg.sampleRateText },
                    { title: "CHANNELS", value: eeg.channelCountText },
                    { title: "SAMPLES", value: eeg.sampleCountText }
                ]
                delegate: Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 78
                    radius: 10
                    color: panelColor
                    Column {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.leftMargin: 14
                        spacing: 5
                        Label { text: modelData.title; color: mutedColor; font.pixelSize: 11; font.bold: true }
                        Label { text: modelData.value; color: "#f4f7fb"; font.pixelSize: 17; elide: Text.ElideRight; width: parent.parent.width - 28 }
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 240
            radius: 12
            color: panelColor
            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 16
                spacing: 8
                RowLayout {
                    Layout.fillWidth: true
                    Label { text: "Live waveform · channel 1"; color: "#f4f7fb"; font.pixelSize: 17; font.bold: true }
                    Item { Layout.fillWidth: true }
                    Label { text: "raw stream units"; color: mutedColor; font.pixelSize: 12 }
                }
                Canvas {
                    id: waveform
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
                            const y = height - ((values[i] - minimum) / span) * (height - 16) - 8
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
                Layout.preferredHeight: 112
                radius: 10
                color: panelColor
                Column {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 6
                    Label { text: "RELATIVE BAND POWER"; color: mutedColor; font.pixelSize: 11; font.bold: true }
                    Row {
                        spacing: 22
                        Label { text: "θ  " + eeg.thetaText; color: "#f4f7fb"; font.pixelSize: 16 }
                        Label { text: "α  " + eeg.alphaText; color: "#f4f7fb"; font.pixelSize: 16 }
                        Label { text: "β  " + eeg.betaText; color: "#f4f7fb"; font.pixelSize: 16 }
                    }
                    Label { text: eeg.analysisStatus; color: mutedColor; font.pixelSize: 11; wrapMode: Text.Wrap }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 112
                radius: 10
                color: panelColor
                Column {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 6
                    Label { text: "DATA STATUS"; color: mutedColor; font.pixelSize: 11; font.bold: true }
                    Label { text: eeg.qualityStatus; color: "#f4f7fb"; font.pixelSize: 14; wrapMode: Text.Wrap }
                    Label { text: "Only exact flatlines are warned; electrode contact and focus remain unassessed."; color: mutedColor; font.pixelSize: 11; wrapMode: Text.Wrap }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: gameControls.implicitHeight + 24
            radius: 10
            color: panelColor
            RowLayout {
                id: gameControls
                anchors.fill: parent
                anchors.margins: 12
                Label { text: "GAME"; color: mutedColor; font.pixelSize: 11; font.bold: true }
                Label { Layout.fillWidth: true; text: games.status; color: "#f4f7fb"; elide: Text.ElideRight }
                ComboBox {
                    id: gamePicker
                    Layout.preferredWidth: 230
                    model: games.availableGames
                    textRole: "name"
                    valueRole: "id"
                }
                Button {
                    text: "Launch game"
                    enabled: gamePicker.currentIndex >= 0 && !games.running
                    onClicked: games.launchGame(gamePicker.currentValue)
                }
                Button { text: "Stop game"; onClicked: games.stop() }
            }
        }
    }
}
