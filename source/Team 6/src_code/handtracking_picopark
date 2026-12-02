"""Camera OBBY: gesture-controlled platformer.
Install: python -m pip install opencv-python mediapipe numpy
Run:    python camera_obby_multiplayer.py

Controls (mirrored camera):
  Right hand alone = move right; left hand alone = move left
  Both hands = stop horizontal movement; blink = jump
  1-5 raised fingers = speed; R = restart; M = menu; Q/Esc = quit
Menu: Left/Right = choose level; P = toggle co-op; C/T = P1 colors; U/Y = P2 colors;
      Enter = play. In co-op, stand in separate camera halves; blink to jump.
"""
import cv2
import mediapipe as mp
import math
import time

CAMERA_INDEX = 0
CAMERA_WIDTH, CAMERA_HEIGHT = 1280, 720
GAME_TOP_RATIO = 0.62
PLAYER_SIZE = 34
GRAVITY = 1.05
JUMP_VELOCITY = -15.5
BASE_SPEED = 3.0
SPEED_PER_FINGER = 1.8
BLINK_EAR_THRESHOLD = 0.21
BLINK_COOLDOWN = 0.55

# OpenCV colors are BGR.
CREATURE_COLORS = [
    ("Pink", (210, 125, 255)),
    ("Green", (145, 235, 170)),
    ("Yellow", (40, 220, 255)),
    ("Blue", (230, 150, 65)),
    ("Lavender", (220, 175, 190)),
    ("Purple", (120, 90, 230)),
    ("White", (235, 235, 245)),
]
TRAIL_COLORS = [
    ("Pink", (210, 105, 245)),
    ("Cyan", (255, 220, 70)),
    ("Gold", (30, 190, 255)),
    ("Green", (100, 240, 130)),
    ("White", (235, 235, 235)),
    ("Purple", (190, 100, 255)),
    ("Off", None),
]

mp_hands = mp.solutions.hands
mp_face_mesh = mp.solutions.face_mesh
LEFT_EYE = [362, 385, 387, 263, 373, 380]
RIGHT_EYE = [33, 160, 158, 133, 153, 144]


def eye_aspect_ratio(landmarks, indices, width, height):
    pts = [(landmarks[i].x * width, landmarks[i].y * height) for i in indices]
    p1, p2, p3, p4, p5, p6 = pts
    horizontal = math.dist(p1, p4)
    if horizontal == 0:
        return 1.0
    return (math.dist(p2, p6) + math.dist(p3, p5)) / (2.0 * horizontal)


def count_fingers(hand_landmarks):
    lm = hand_landmarks.landmark
    count = sum(lm[tip].y < lm[pip].y for tip, pip in
                [(8, 6), (12, 10), (16, 14), (20, 18)])
    thumb_extension = math.hypot(lm[4].x - lm[5].x, lm[4].y - lm[5].y)
    if thumb_extension > 0.12:
        count += 1
    return max(1, min(5, count))


def label(img, text, x, y, color=(255, 255, 255), scale=0.55):
    cv2.putText(img, text, (int(x), int(y)), cv2.FONT_HERSHEY_SIMPLEX,
                scale, color, 1, cv2.LINE_AA)


def make_level(level_number, width, height):
    """Return world geometry. Level 1 deliberately keeps the original layout."""
    floor_y = height - 48
    if level_number == 1:
        platforms = [
            (0, floor_y, 210, 48),
            (270, floor_y - 78, 150, 18),
            (485, floor_y - 145, 145, 18),
            (690, floor_y - 85, 150, 18),
            (905, floor_y - 165, 155, 18),
            (1125, floor_y - 95, max(170, width - 1125), 18),
        ]
        return {
            "name": "Level 1", "width": width, "platforms": platforms,
            "lava": [], "switch": None, "door": None,
            "goal": (width - 90, floor_y - 102, 42, 102),
            "start": (55.0, float(floor_y - PLAYER_SIZE)),
        }

    # Levels 2 and 3 use a wider world and a rising, camera-following route.
    world_width = int(width * 2.25)
    if level_number == 2:
        platforms = [
            (0, floor_y, 245, 48),
            (300, floor_y - 95, 145, 18),
            (520, floor_y - 195, 135, 18),
            (735, floor_y - 295, 145, 18),
            (950, floor_y - 215, 145, 18),
            (1165, floor_y - 325, 140, 18),
            (1380, floor_y - 425, 150, 18),
            (1605, floor_y - 350, 150, 18),
            (1830, floor_y - 455, 190, 18),
        ]
        lava = [
            (245, floor_y - 14, 55, 14), (445, floor_y - 14, 75, 14),
            (655, floor_y - 14, 80, 14), (880, floor_y - 14, 70, 14),
            (1095, floor_y - 14, 70, 14), (1305, floor_y - 14, 75, 14),
            (1530, floor_y - 14, 75, 14), (1755, floor_y - 14, 75, 14),
        ]
        switch = (1000, floor_y - 255, 28, 40)
        door = (1940, floor_y - 557, 48, 102)
        goal = (1995, floor_y - 455, 42, 102)
        name = "Level 2"
    else:
        # Zig-zag route: climb, travel left, climb again, then cross right.
        platforms = [
            (0, floor_y, 235, 48),
            (290, floor_y - 105, 140, 18),
            (505, floor_y - 210, 140, 18),
            (720, floor_y - 315, 140, 18),
            (930, floor_y - 420, 140, 18),
            (700, floor_y - 525, 140, 18),
            (475, floor_y - 625, 140, 18),
            (700, floor_y - 725, 140, 18),
            (925, floor_y - 825, 140, 18),
            (1150, floor_y - 725, 140, 18),
            (1375, floor_y - 625, 140, 18),
            (1600, floor_y - 525, 140, 18),
            (1825, floor_y - 625, 190, 18),
        ]
        lava = [
            (235, floor_y - 14, 55, 14), (430, floor_y - 14, 75, 14),
            (645, floor_y - 14, 75, 14), (860, floor_y - 14, 70, 14),
            (1070, floor_y - 14, 80, 14),
        ]
        switch = (505, floor_y - 670, 28, 40)
        door = (1935, floor_y - 727, 48, 102)
        goal = (1995, floor_y - 625, 42, 102)
        name = "Level 3"

    return {
        "name": name, "width": world_width, "platforms": platforms,
        "lava": lava, "switch": switch, "door": door, "goal": goal,
        "start": (55.0, float(floor_y - PLAYER_SIZE)),
    }


def reset_player(level):
    return {"x": level["start"][0], "y": level["start"][1],
            "vy": 0.0, "on_ground": False, "won": False, "dead": False, "died": False}


def overlap(a, b):
    return (a[0] < b[0] + b[2] and a[0] + a[2] > b[0] and
            a[1] < b[1] + b[3] and a[1] + a[3] > b[1])


def draw_creature(frame, x, y, color, size=PLAYER_SIZE):
    x, y = int(x), int(y)
    cv2.rectangle(frame, (x + 3, y + 7), (x + size - 3, y + size - 2), color, -1)
    cv2.circle(frame, (x + 10, y + 10), 8, color, -1)
    cv2.circle(frame, (x + size - 10, y + 10), 8, color, -1)
    cv2.circle(frame, (x + 11, y + 17), 3, (35, 35, 45), -1)
    cv2.circle(frame, (x + size - 11, y + 17), 3, (35, 35, 45), -1)
    cv2.line(frame, (x + 8, y + size - 1), (x + 5, y + size + 5), color, 4)
    cv2.line(frame, (x + size - 8, y + size - 1),
             (x + size - 5, y + size + 5), color, 4)


def draw_menu(frame, selected_level, creature_indices, trail_indices, multiplayer):
    h, w = frame.shape[:2]
    shade = frame.copy()
    cv2.rectangle(shade, (w // 2 - 440, 55), (w // 2 + 440, h - 35), (17, 22, 38), -1)
    frame[:] = cv2.addWeighted(frame, 0.35, shade, 0.65, 0)
    label(frame, "CAMERA OBBY", w // 2 - 175, 112, (120, 255, 220), 1.25)
    label(frame, "LEVEL SELECT", w // 2 - 75, 158, (245, 245, 255), 0.58)
    levels = ["LEVEL 1", "LEVEL 2", "LEVEL 3"]
    for i, level_text in enumerate(levels):
        y = 205 + i * 43
        color = (100, 255, 190) if i + 1 == selected_level else (225, 225, 235)
        if i + 1 == selected_level:
            cv2.rectangle(frame, (w // 2 - 150, y - 25), (w // 2 + 150, y + 10),
                          (55, 75, 85), 2)
        label(frame, level_text, w // 2 - 55, y, color, 0.52)

    label(frame, f"MODE: {'2 PLAYER CO-OP' if multiplayer else '1 PLAYER'}  (P to toggle)",
          w // 2 - 205, 355, (120, 255, 220), 0.52)

    col_x = [w // 2 - 245, w // 2 + 45]
    for pi, x in enumerate(col_x):
        color_name, color_bgr = CREATURE_COLORS[creature_indices[pi]]
        trail_name, trail_bgr = TRAIL_COLORS[trail_indices[pi]]
        label(frame, f"PLAYER {pi + 1}", x, 410, (255, 225, 150), 0.58)
        draw_creature(frame, x + 12, 430, color_bgr, 36)
        label(frame, f"Creature: {color_name}", x + 62, 450, (245, 230, 255), 0.48)
        if trail_bgr is not None:
            cv2.line(frame, (x + 12, 490), (x + 50, 490), trail_bgr, 7, cv2.LINE_AA)
        else:
            cv2.line(frame, (x + 12, 490), (x + 50, 490), (100, 100, 110), 2, cv2.LINE_AA)
        label(frame, f"Trail: {trail_name}", x + 62, 496, (245, 230, 255), 0.48)

    label(frame, "P1: C = creature color   T = trail color", w // 2 - 285, 555,
          (210, 230, 245), 0.48)
    label(frame, "P2: U = creature color   Y = trail color", w // 2 - 285, 585,
          (210, 230, 245), 0.48)
    label(frame, "LEFT / RIGHT: select level     ENTER: play     Q: quit",
          w // 2 - 285, 625, (120, 255, 220), 0.48)


def main():
    cap = cv2.VideoCapture(CAMERA_INDEX)
    cap.set(cv2.CAP_PROP_FRAME_WIDTH, CAMERA_WIDTH)
    cap.set(cv2.CAP_PROP_FRAME_HEIGHT, CAMERA_HEIGHT)
    if not cap.isOpened():
        raise RuntimeError("Could not open camera. Check camera permissions and close other camera apps.")

    hands = mp_hands.Hands(static_image_mode=False, max_num_hands=4,
                           model_complexity=1, min_detection_confidence=0.60,
                           min_tracking_confidence=0.60)
    face_mesh = mp_face_mesh.FaceMesh(static_image_mode=False, max_num_faces=2,
                                      refine_landmarks=True,
                                      min_detection_confidence=0.55,
                                      min_tracking_confidence=0.55)

    selected_level = 1
    creature_indices = [0, 1]
    trail_indices = [0, 1]
    multiplayer = False
    mode = "menu"
    level = None
    players = []
    trails = [[], []]
    last_blink_times = [0.0, 0.0]
    eyes_were_closed = [False, False]
    switch_on = False

    print("Camera OBBY: each player stands in one half of the camera view.")
    print("Within your half: right hand = right, left hand = left, blink = jump.")
    print("Menu: arrows choose level, P toggles co-op; C/T customize P1; U/Y customize P2; Enter plays.")

    def new_players(current_level):
        p1 = reset_player(current_level)
        p2 = reset_player(current_level)
        p1["x"] = current_level["start"][0]
        p2["x"] = min(current_level["width"] - PLAYER_SIZE, p1["x"] + 72)
        return [p1, p2]

    def update_player(p, direction, speed, jump, other, current_level, frame_h):
        p["died"] = False
        if p["won"] or p["dead"]:
            return
        old_x, old_y = p["x"], p["y"]
        proposed_x = max(0, min(current_level["width"] - PLAYER_SIZE,
                                p["x"] + direction * speed))
        proposed_box = (proposed_x, p["y"], PLAYER_SIZE, PLAYER_SIZE)
        # Characters are solid against each other, including side-to-side contact.
        other_box = (other["x"], other["y"], PLAYER_SIZE, PLAYER_SIZE)
        if overlap(proposed_box, other_box):
            if p["y"] + PLAYER_SIZE > other["y"] + 5 and p["y"] < other["y"] + PLAYER_SIZE - 5:
                proposed_x = old_x
        if current_level["door"] and not switch_on:
            if overlap((proposed_x, p["y"], PLAYER_SIZE, PLAYER_SIZE), current_level["door"]):
                proposed_x = old_x
        p["x"] = proposed_x

        if jump and p["on_ground"]:
            p["vy"] = JUMP_VELOCITY
            p["on_ground"] = False

        old_bottom = p["y"] + PLAYER_SIZE
        p["vy"] += GRAVITY
        p["y"] += p["vy"]
        p["on_ground"] = False
        if p["vy"] >= 0:
            # Land on level platforms.
            for px, py, pw, ph in current_level["platforms"]:
                horizontal = p["x"] + PLAYER_SIZE > px and p["x"] < px + pw
                crossed = old_bottom <= py and p["y"] + PLAYER_SIZE >= py
                if horizontal and crossed:
                    p["y"] = py - PLAYER_SIZE
                    p["vy"] = 0
                    p["on_ground"] = True
                    break
            # Land on the other player: standing on heads is supported physics.
            if other["x"] + PLAYER_SIZE > p["x"] and other["x"] < p["x"] + PLAYER_SIZE:
                if old_bottom <= other["y"] + 8 and p["y"] + PLAYER_SIZE >= other["y"] and p["vy"] >= 0:
                    p["y"] = other["y"] - PLAYER_SIZE
                    p["vy"] = 0
                    p["on_ground"] = True

        box = (p["x"], p["y"], PLAYER_SIZE, PLAYER_SIZE)
        if any(overlap(box, hazard) for hazard in current_level["lava"]) or p["y"] > frame_h + 180:
            p.update(reset_player(current_level))
            p["died"] = True

    try:
        while True:
            ok, raw = cap.read()
            if not ok:
                print("Could not read camera frame.")
                break
            frame = cv2.flip(raw, 1)
            h, w = frame.shape[:2]
            game_top = int(h * GAME_TOP_RATIO)

            rgb = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
            hand_result = hands.process(rgb)
            face_result = face_mesh.process(rgb)

            # Fixed left/right camera zones keep player assignments predictable.
            controls = [{"right": False, "left": False, "fingers": [], "jump": False},
                        {"right": False, "left": False, "fingers": [], "jump": False}]
            if hand_result.multi_hand_landmarks:
                for i, hand_lms in enumerate(hand_result.multi_hand_landmarks):
                    wrist = hand_lms.landmark[0]
                    wx, wy = int(wrist.x * w), int(wrist.y * h)
                    player_index = (0 if (not multiplayer or wrist.x < 0.5) else 1)
                    hand_label = "Right"
                    if hand_result.multi_handedness:
                        hand_label = hand_result.multi_handedness[i].classification[0].label
                    controls[player_index]["right"] |= hand_label == "Right"
                    controls[player_index]["left"] |= hand_label == "Left"
                    controls[player_index]["fingers"].append(count_fingers(hand_lms))
                    cv2.putText(frame, f"P{player_index + 1} {hand_label}",
                                (wx, max(25, wy - 12)), cv2.FONT_HERSHEY_SIMPLEX,
                                0.48, (80, 255, 255), 1, cv2.LINE_AA)

            now = time.time()
            if face_result.multi_face_landmarks:
                # Sort faces by horizontal center: left face = P1, right face = P2.
                faces = sorted(face_result.multi_face_landmarks,
                               key=lambda f: sum(pt.x for pt in f.landmark[0:1]))
                for i, face_mesh_lms in enumerate(faces[:2]):
                    face = face_mesh_lms.landmark
                    center_x = sum(face[idx].x for idx in [33, 263]) / 2
                    player_index = (0 if (not multiplayer or center_x < 0.5) else 1)
                    ear = (eye_aspect_ratio(face, LEFT_EYE, w, h) +
                           eye_aspect_ratio(face, RIGHT_EYE, w, h)) / 2.0
                    closed = ear < BLINK_EAR_THRESHOLD
                    if closed and not eyes_were_closed[player_index] and now - last_blink_times[player_index] > BLINK_COOLDOWN:
                        controls[player_index]["jump"] = True
                        last_blink_times[player_index] = now
                    eyes_were_closed[player_index] = closed
                    cv2.putText(frame, f"PLAYER {player_index + 1}",
                                (int(center_x * w) - 45, 35), cv2.FONT_HERSHEY_SIMPLEX,
                                0.55, (120, 255, 210), 2, cv2.LINE_AA)
            else:
                eyes_were_closed = [False, False]

            if mode == "menu":
                draw_menu(frame, selected_level, creature_indices, trail_indices, multiplayer)
            else:
                if level is None:
                    level = make_level(selected_level, w, h)
                    players = new_players(level) if multiplayer else [reset_player(level)]
                    trails = [[], []]
                    switch_on = False

                active_players = players if multiplayer else players[:1]
                for pi, p in enumerate(active_players):
                    c = controls[pi]
                    if c["right"] and not c["left"]:
                        direction = 1
                    elif c["left"] and not c["right"]:
                        direction = -1
                    else:
                        direction = 0
                    fingers = c["fingers"]
                    speed_level = max(fingers) if fingers else 1
                    move_speed = BASE_SPEED + (speed_level - 1) * SPEED_PER_FINGER
                    other = active_players[1 - pi] if multiplayer else {"x": -9999, "y": -9999}
                    update_player(p, direction, move_speed, c["jump"], other, level, h)

                # In co-op, either player's death sends BOTH players back to the start.
                if multiplayer and any(p.get("died", False) for p in active_players):
                    players = new_players(level)
                    active_players = players
                    trails = [[], []]
                    switch_on = False
                
                # A single player can activate the pressure switch; the partner can then pass.
                if level["switch"] and not switch_on:
                    for p in active_players:
                        if overlap((p["x"], p["y"], PLAYER_SIZE, PLAYER_SIZE), level["switch"]):
                            switch_on = True
                            break

                for p in active_players:
                    pbox = (p["x"], p["y"], PLAYER_SIZE, PLAYER_SIZE)
                    door_blocked = level["door"] and not switch_on
                    if overlap(pbox, level["goal"]) and not door_blocked and p["on_ground"]:
                        p["won"] = True
                all_won = all(p["won"] for p in active_players)

                for pi, p in enumerate(active_players):
                    trails[pi].append((p["x"], p["y"]))
                    trails[pi] = trails[pi][-5:]

                if selected_level == 1:
                    camera_x, camera_y = 0, 0
                else:
                    focus_x = sum(p["x"] for p in active_players) / len(active_players)
                    focus_y = min(p["y"] for p in active_players)
                    camera_x = max(0, min(level["width"] - w, focus_x - w * 0.38))
                    camera_y = min(0, focus_y - h * 0.48)

                overlay = frame.copy()
                cv2.rectangle(overlay, (0, game_top), (w, h), (18, 22, 35), -1)
                frame = cv2.addWeighted(frame, 0.48, overlay, 0.52, 0)
                cv2.rectangle(frame, (0, game_top), (w, game_top + 42), (25, 30, 45), -1)
                label(frame, f"LEVEL {selected_level}" + ("  |  CO-OP" if multiplayer else ""),
                      18, game_top + 28, (255, 255, 255), 0.58)

                for pi, p in enumerate(active_players):
                    trail_color = TRAIL_COLORS[trail_indices[pi]][1]
                    if trail_color and len(trails[pi]) > 1:
                        alphas = [0.10, 0.18, 0.29, 0.42]
                        for ti, (tx, ty) in enumerate(trails[pi][:-1][-4:]):
                            smear = frame.copy()
                            draw_creature(smear, tx - camera_x, ty - camera_y, trail_color)
                            alpha = alphas[-min(4, len(trails[pi]) - 1) + ti]
                            frame = cv2.addWeighted(smear, alpha, frame, 1 - alpha, 0)

                for px, py, pw, ph in level["platforms"]:
                    sx, sy = int(px - camera_x), int(py - camera_y)
                    if sx + pw >= 0 and sx <= w:
                        cv2.rectangle(frame, (sx, sy), (sx + pw, sy + ph), (75, 210, 170), -1)
                        cv2.rectangle(frame, (sx, sy), (sx + pw, sy + ph), (210, 255, 235), 2)
                for hx, hy, hw, hh in level["lava"]:
                    sx, sy = int(hx - camera_x), int(hy - camera_y)
                    cv2.rectangle(frame, (sx, sy), (sx + hw, sy + hh), (20, 65, 245), -1)
                if level["switch"]:
                    sx, sy, sw, sh = level["switch"]
                    sx, sy = int(sx - camera_x), int(sy - camera_y)
                    cv2.rectangle(frame, (sx, sy), (sx + sw, sy + sh),
                                  (80, 230, 100) if switch_on else (0, 210, 255), -1)
                    label(frame, "ON" if switch_on else "SWITCH", sx - 15, sy - 8,
                          (255, 255, 255), 0.42)
                if level["door"]:
                    dx, dy, dw, dh = level["door"]
                    dx, dy = int(dx - camera_x), int(dy - camera_y)
                    if not switch_on:
                        cv2.rectangle(frame, (dx, dy), (dx + dw, dy + dh), (90, 75, 210), -1)
                        label(frame, "LOCKED", dx - 8, dy - 8, (255, 255, 255), 0.42)
                    else:
                        cv2.rectangle(frame, (dx, dy), (dx + dw, dy + dh), (80, 220, 120), 3)
                gx, gy, gw, gh = level["goal"]
                gx, gy = int(gx - camera_x), int(gy - camera_y)
                cv2.rectangle(frame, (gx, gy), (gx + gw, gy + gh), (40, 190, 255), -1)
                label(frame, "GOAL", gx - 5, gy - 8, (255, 255, 255), 0.5)

                for pi, p in enumerate(active_players):
                    color = CREATURE_COLORS[creature_indices[pi]][1]
                    draw_creature(frame, p["x"] - camera_x, p["y"] - camera_y, color)
                    label(frame, f"P{pi + 1}", p["x"] - camera_x + 5,
                          p["y"] - camera_y - 8, (255, 255, 255), 0.4)
                cv2.rectangle(frame, (0, 0), (w, 86), (15, 18, 28), -1)
                if multiplayer:
                    label(frame, "P1: LEFT CAMERA HALF | P2: RIGHT CAMERA HALF | BLINK = JUMP",
                          18, 28, (100, 255, 220), 0.49)
                    label(frame, f"P1 {'DONE' if players[0]['won'] else 'PLAYING'}   P2 {'DONE' if players[1]['won'] else 'PLAYING'}   R: RESTART | M: MENU",
                          18, 56, (255, 220, 120), 0.5)
                else:
                    label(frame, "RIGHT HAND = RIGHT | LEFT HAND = LEFT | BLINK = JUMP",
                          18, 28, (100, 255, 220), 0.52)
                    label(frame, "R = RESTART | M = MENU | Q = QUIT", 18, 56,
                          (230, 230, 230), 0.48)
                if selected_level > 1:
                    objective = "Touch the yellow switch to unlock the door!"
                    if switch_on:
                        objective = "Switch activated! Reach the goal!"
                    label(frame, objective, 18, game_top + 68, (255, 235, 145), 0.48)
                if all_won:
                    cv2.rectangle(frame, (w // 2 - 205, h // 2 - 60),
                                  (w // 2 + 205, h // 2 + 65), (20, 35, 45), -1)
                    label(frame, "TEAM LEVEL COMPLETE!" if multiplayer else "LEVEL COMPLETE!",
                          w // 2 - 155, h // 2, (100, 255, 190), 0.78)
                    label(frame, "Press ENTER for next level or M for menu",
                          w // 2 - 175, h // 2 + 35, (255, 255, 255), 0.48)

            cv2.imshow("camera obby", frame)
            key = cv2.waitKey(1) & 0xFF
            if key in (ord('q'), 27):
                break
            if mode == "menu":
                if key in (ord('a'), 81, 2424832):
                    selected_level = max(1, selected_level - 1)
                elif key in (ord('d'), 83, 2555904):
                    selected_level = min(3, selected_level + 1)
                elif key == ord('p'):
                    multiplayer = not multiplayer
                elif key == ord('c'):
                    creature_indices[0] = (creature_indices[0] + 1) % len(CREATURE_COLORS)
                elif key == ord('t'):
                    trail_indices[0] = (trail_indices[0] + 1) % len(TRAIL_COLORS)
                elif key == ord('u'):
                    creature_indices[1] = (creature_indices[1] + 1) % len(CREATURE_COLORS)
                elif key == ord('y'):
                    trail_indices[1] = (trail_indices[1] + 1) % len(TRAIL_COLORS)
                elif key in (10, 13, 32):
                    level = make_level(selected_level, w, h)
                    players = new_players(level) if multiplayer else [reset_player(level)]
                    trails = [[], []]
                    switch_on = False
                    mode = "game"
            else:
                if key == ord('r'):
                    level = make_level(selected_level, w, h)
                    players = new_players(level) if multiplayer else [reset_player(level)]
                    trails = [[], []]
                    switch_on = False
                elif key == ord('m'):
                    mode = "menu"
                    level = None
                    players = []
                elif key in (10, 13) and all(p["won"] for p in (players if multiplayer else players[:1])):
                    selected_level = min(3, selected_level + 1)
                    level = make_level(selected_level, w, h)
                    players = new_players(level) if multiplayer else [reset_player(level)]
                    trails = [[], []]
                    switch_on = False

            cv2.imshow("camera obby", frame)
    finally:
        cap.release()
        hands.close()
        face_mesh.close()
        cv2.destroyAllWindows()


if __name__ == "__main__":
    main()

