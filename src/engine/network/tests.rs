use std::io::Write;
use std::net::TcpStream;
use std::time::{Duration, Instant};

use super::*;

/// Runs all games until something is true.
fn wait(games: &mut [Network], what: &str, done: impl Fn(&[Network]) -> bool) {
    let start = Instant::now();
    while !done(games) {
        assert!(start.elapsed() < Duration::from_secs(5), "{what}");
        games.iter_mut().for_each(Network::update);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn games(joining: usize, most_players: usize) -> Vec<Network> {
    let mut games = vec![Network::default()];
    games[0].host(0, most_players).unwrap();
    let port = games[0].port();
    for _ in 0..joining {
        let mut game = Network::default();
        game.join("127.0.0.1", port);
        games.push(game);
        let index = games.len() - 1;
        wait(&mut games, "joins", |games| games[index].state() != NetworkState::Joining);
    }
    games
}

fn texts(game: &mut Network) -> Vec<(u8, String)> {
    let events = std::iter::from_fn(|| game.receive());
    let message = |event| match event {
        NetworkEvent::Message { from, text } => Some((from, text)),
        _ => None,
    };
    events.filter_map(message).collect()
}

fn settle(games: &mut [Network]) {
    for _ in 0..40 {
        games.iter_mut().for_each(Network::update);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn everybody_gets_a_message_and_one_player_can_too() {
    let mut games = games(2, 8);
    settle(&mut games);
    assert_eq!(games.iter().map(Network::id).collect::<Vec<_>>(), [1, 2, 3]);
    for game in &mut games {
        assert_eq!(game.players(), [1, 2, 3]);
        texts(game);
    }
    games[1].send("to all: ä|1", None).unwrap();
    games[1].send("only for 3", Some(3)).unwrap();
    games[0].send("from the host", Some(2)).unwrap();
    settle(&mut games);
    assert_eq!(texts(&mut games[0]), [(2, "to all: ä|1".to_string())]);
    assert_eq!(texts(&mut games[1]), [(1, "from the host".to_string())]);
    let both = [(2, "to all: ä|1".to_string()), (2, "only for 3".to_string())];
    assert_eq!(texts(&mut games[2]), both);
}

#[test]
fn fast_messages_find_the_fast_way_and_stay_in_order() {
    let mut games = games(2, 8);
    wait(&mut games, "UDP opens", |games| games.iter().all(Network::uses_fast_packets));
    games.iter_mut().for_each(|game| drop(texts(game)));
    for number in 0..50 {
        games[2].send_fast(&number.to_string(), None).unwrap();
    }
    settle(&mut games);
    for game in &mut games[..2] {
        let numbers: Vec<i32> = texts(game)
            .iter()
            .map(|(from, text)| {
                assert_eq!(*from, 3);
                text.parse().unwrap()
            })
            .collect();
        assert!(numbers.len() > 40 && numbers.is_sorted(), "{numbers:?}");
    }
    // too large for a packet, so it takes the safe way
    let long = "x".repeat(5000);
    games[0].send_fast(&long, None).unwrap();
    settle(&mut games);
    assert_eq!(texts(&mut games[1]), [(1, long)]);
}

#[test]
fn a_full_game_and_a_wrong_address_say_why() {
    let mut games = games(2, 2);
    assert_eq!(games[1].state(), NetworkState::Joined);
    assert_eq!(games[2].receive(), Some(NetworkEvent::Closed("the game is full".into())));
    assert_eq!(games[2].state(), NetworkState::Off);
    assert_eq!(games[0].players(), [1, 2]);

    games[2].join("not an address", 1);
    wait(&mut games, "stops", |games| games[2].state() == NetworkState::Off);
    let Some(NetworkEvent::Closed(reason)) = games[2].receive() else { panic!() };
    assert!(reason.contains("not an address"), "{reason}");
}

#[test]
fn leaving_is_told_to_the_others() {
    let mut games = games(2, 8);
    settle(&mut games);
    games[1].stop();
    wait(&mut games, "player 2 leaves", |games| games[2].players() == [1, 3]);
    assert_eq!(games[0].players(), [1, 3]);
    assert!(std::iter::from_fn(|| games[2].receive()).any(|event| event == NetworkEvent::Left(2)));
    games[0].stop();
    wait(&mut games, "the host ends it", |games| games[2].state() == NetworkState::Off);
    let last = std::iter::from_fn(|| games[2].receive()).last();
    assert!(matches!(last, Some(NetworkEvent::Closed(_))));
}

#[test]
fn a_stranger_with_wrong_bytes_changes_nothing() {
    let mut games = games(1, 8);
    let mut stranger = TcpStream::connect(("127.0.0.1", games[0].port())).unwrap();
    stranger.write_all(&u32::MAX.to_le_bytes()).unwrap();
    let mut other = TcpStream::connect(("127.0.0.1", games[0].port())).unwrap();
    other.write_all(&[5, 0, 0, 0, 6, 2, 0, b'h', b'i']).unwrap();
    settle(&mut games);
    assert_eq!(games[0].players(), [1, 2]);
    assert_eq!(texts(&mut games[0]), []);
    games[1].send("still works", None).unwrap();
    settle(&mut games);
    assert_eq!(texts(&mut games[0]), [(2, "still works".to_string())]);
}
