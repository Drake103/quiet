# The client

_Drafted: 2026-11-18. How the game's window plays through the network as it stands: the roles one binary takes, the
session a window holds, and how the server's walkers become the soldiers drawn
([ADR 0017](../adr/0017-the-window-plays-through-a-session-whatever-its-role.md))._

## One binary, three roles

| Run | Role | What it does |
|---|---|---|
| `quiet` | alone (`Role::Alone`) | hosts the valley on a port of this machine's loopback that nobody is told of, and joins it |
| `quiet --host [PORT]` | host (`Role::Host`) | hosts on every network the machine is on (UDP 28770 unless given), and joins itself over loopback; friends join it |
| `quiet --join ADDRESS` | guest (`Role::Join`) | joins the host at an address, port 28770 unless it names one |
| `quiet --headless --host [PORT]` | dedicated server | no window, no GPU, no player of its own: the server's thread, and a log line as each player comes and goes |

`--dummies N` gives a host N wandering walkers; `--name` is the player's name on the server; `--link
"latency/jitter/loss/duplicates"` puts faults on this program's own link, to play as over a bad line. There is no
game without a server: a window always plays through a session ([ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md)).

## The session

`crates/quiet/src/net.rs`. `Session::open` starts the server if the role hosts ([the server](server.md)), makes the
same valley the server made, and opens a client session over a UDP socket on its own thread
([the network](network.md)). Each frame `Session::advance` hands the client what the server sent, advances it by
the real time since the last frame with this frame's command, and sends what that made; a refusal or a server
gone silent ends the program with the reason. Dropping the session says goodbye, so the seat is freed at once.

`Session::seen` is every walker this end is shown: where its feet are, drawn between ticks; where it looks; and,
of this program's own walker alone, its velocity and whether it crouches. Others are known only as places and
views: the server sends no more of them.

## From the keys to the server, and back to the screen

In `crates/quiet/src/character.rs`, every frame in this order:

1. `look`: the mouse turns the view.
2. `intend`: the keys, the mouse buttons and the view become this frame's command (`Intent`): the view, the
   movement along it, and the buttons that ask the walker for a crouch, a walk or a sprint. Aiming holds the walk
   button and one of the game's own. Lying down is asked as a crouch at a walk.
3. `exchange`: the session is advanced with that command.
4. `carry`: each walker seen gets a soldier (spawned the first frame it is seen, removed when it is not), and each
   soldier is carried to its walker's place. This program's own soldier (`Own`) takes its velocity from its
   predicted walker and its stance, pace and aim from the player's intent; another's velocity is read off how its
   place changes, its pace off that speed, and it stands. Facing, gait and stride ease as before
   ([characters](characters.md#motion)).
5. The body is posed and the camera follows the own soldier.

The lineup (`--lineup`) has no session: it shows clips.

## Unattended

A window keeps real time, because the server does: `--frames N` counts N frames from when this program's own
soldier is in the game (or, in the lineup, loaded), then pictures and leaves. Two runs of the same command are the
same number of frames, not the same instant of the game.

## Seen working

2026-11-18, one machine: alone, running through its own host (`net-run.png`); a host with 14 dummies; a dedicated
server with two guests joining in turn, one aiming and stepping sideways, one crawling with another walker in view
(`net-3.jpg`, in `/home2/quiet-research/shots/`). A window drew at 16.7 to 19.6 ms a frame, on a machine busy with
other work.

## What is not built

- **Others stand and never aim**: the server sends their places and views only, so a crouching, crawling or aiming
  friend is drawn standing and unarmed-handed (roadmap P2.3). Their velocity is read off their place, a little
  late.
- **Lying down is the server's crouch at a walk, drawn lying**: the walker's body is still a crouched one
  (roadmap P2.1). No jump key.
- Props do not block: the server's level is the ground alone (roadmap P2.5).
- No menu, no lobby, no reconnecting: a role is a command-line flag, and a lost server ends the program.
- Nothing was played between two machines, or by two people at once.
- An unattended window's picture is not the same instant twice; the golden runs that are (P1.6) are not built.

## Sources

- `crates/quiet/src/net.rs`: `Role`, `Session`, `Seen`; tests `an_address_without_a_port_gets_the_usual_one`,
  `a_program_alone_joins_its_own_host_and_is_shown_its_soldier`
- `crates/quiet/src/character.rs`: `Intent`, `Own`, `intend`, `exchange`, `carry`, `pace_at`
- `crates/quiet/src/main.rs`: `Args`, `session`, `report`
- [the server](server.md), [the network](network.md), [the engine](engine.md)
