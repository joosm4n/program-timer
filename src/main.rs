use std::io::{self, Write};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    #[arg(
        short,
        long,
        default_value_t = false,
        help = "more output as the program runs"
    )]
    pub verbose: bool,

    #[arg(
        short,
        long,
        default_value_t = 1,
        help = "how many repeats of the program to do: default = 1"
    )]
    pub repeats: usize,

    #[arg(short, long, default_value_t = false, help = "shows debug output")]
    pub debug: bool,

    #[arg(
        short,
        long,
        default_value_t = false,
        help = "displays stdout and stderr of run programs"
    )]
    pub output: bool,

    #[arg(
        short,
        long,
        default_value_t = false,
        requires = "compared_filepath",
        help = "compare the speed of two different files"
    )]
    pub compare: bool,

    #[arg(help = "path of the program you want to test the speed of")]
    pub filepath: PathBuf,

    #[arg(
        name = "compared_filepath",
        help = "used with --compare, the file of the compared_filepath"
    )]
    pub compared_filepath: Option<PathBuf>,

    #[arg(conflicts_with ="compare", last = true, allow_hyphen_values = true, num_args = 0.., help= "the forwarded args when not using the -c flag")]
    pub forwarded: Vec<String>,

    #[arg(requires = "compare", long = "args-1", allow_hyphen_values = true, num_args = 0.., help="forwarded args for prog1 when using -c flag")]
    pub args_1: Vec<String>,

    #[arg(requires = "compare", long= "args-2", allow_hyphen_values = true, num_args = 0.., help="forwarded args for prog2 when using -c flag")]
    pub args_2: Vec<String>,
}

fn main() {
    let args = Args::parse();
    if args.debug {
        println!("args: {:?}", args);
    }

    println!("Running program timer");

    if !args.compare {
        run_single(args);
    } else {
        run_two(args);
    }
}

#[derive(Debug, Default)]
struct CompareTimes {
    pub names: Vec<String>,
    pub times: Vec<Vec<Duration>>,
}

impl CompareTimes {
    #[allow(dead_code)]
    fn new(num_progs: usize) -> Self {
        Self {
            names: (0..num_progs).map(|x| x.to_string()).collect(),
            times: vec![vec![]; num_progs],
        }
    }
    fn from_names(names: &[&str]) -> Self {
        Self {
            names: names.iter().map(|s| s.to_string()).collect(),
            times: vec![vec![]; names.len()],
        }
    }

    fn average(times: &[Duration]) -> Duration {
        let times: Box<[u128]> = times.iter().map(|x| x.as_nanos()).collect();
        let sum: u128 = times.iter().sum();
        let av = sum as f64 / times.len() as f64;
        Duration::from_nanos_u128(av as u128)
    }
    fn stddev(times: &[Duration]) -> Duration {
        let av = Self::average(times);
        let top: u128 = times
            .iter()
            .map(|x| (x.saturating_sub(av).as_nanos()).pow(2))
            .sum();
        let stddev = f64::sqrt(top as f64 / times.len() as f64);
        Duration::from_nanos_u128(stddev as u128)
    }

    fn iter(&self) -> impl Iterator<Item = (&String, &Vec<Duration>)> {
        self.names.iter().zip(self.times.iter())
    }
}

fn run_single(args: Args) {
    let proc_args = &args.forwarded;

    if args.debug {
        dbg!(proc_args);
    }

    let fullpath = args.filepath.to_string_lossy().to_string();
    let file_name = args
        .filepath
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();

    let mut times = vec![];
    times.reserve_exact(args.repeats);

    for _ in 0..args.repeats {
        if args.verbose {
            println!("Running program {}", &file_name);
        }
        let now = Instant::now();
        let output = match Command::new(&fullpath).args(proc_args).output() {
            Ok(o) => o,
            Err(e) => {
                println!("Failed to execute program {}", &fullpath);
                println!("Error: {e}");
                break;
            }
        };

        let elapsed_time = now.elapsed();
        times.push(elapsed_time);

        if args.output {
            io::stdout().write_all(&output.stdout).unwrap();
            io::stderr().write_all(&output.stderr).unwrap();
        } else {
            let _ = output.stdout;
        }
        if args.verbose {
            println!("Time Taken: {:?}", elapsed_time);
        }
    }

    if args.repeats != 1 {
        let av = CompareTimes::average(&times);
        println!("Program {}: {:?} [average: {:?}]", file_name, &times, av);
    } else {
        println!("Program {}: {:?} ", file_name, &times);
    }
}

use std::sync::Arc;
struct ThreadedData {
    pub args: Arc<Args>,
    pub filename: Arc<str>,
    pub fullpath: Arc<str>,
}

fn time_prog(d: ThreadedData, chunk: &mut [Vec<Duration>]) {
    chunk[0].reserve_exact(d.args.repeats);
    for _ in 0..d.args.repeats {
        if d.args.verbose {
            println!("Running program {}", d.filename);
        }
        let now = Instant::now();
        let output = match Command::new(d.fullpath.as_ref())
            .args(&d.args.args_1)
            .output()
        {
            Ok(o) => o,
            Err(e) => {
                println!("Failed to execute program {}", &d.fullpath);
                println!("Error: {e}");
                break;
            }
        };
        let elapsed_time = now.elapsed();
        chunk[0].push(elapsed_time);

        if d.args.output {
            io::stdout().write_all(&output.stdout).unwrap();
            io::stderr().write_all(&output.stderr).unwrap();
        } else {
            let _ = output.stdout;
        }
        if d.args.verbose {
            println!("Time Taken for {} = {:?}", d.filename, elapsed_time);
        }
    }
}

fn run_two(args: Args) {
    let args = Arc::new(args);
    if args.debug {
        dbg!(&args.args_1);
        dbg!(&args.args_2);
    }

    let first_filepath = args.filepath.clone();
    let second_filepath = args.compared_filepath.as_ref().unwrap().clone();

    let first_fullpath: Arc<str> = first_filepath.to_string_lossy().into();
    let second_fullpath: Arc<str> = second_filepath.to_string_lossy().into();

    let first_filename: Arc<str> = first_filepath.file_name().unwrap().to_string_lossy().into();
    let second_filename: Arc<str> = second_filepath
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into();

    let mut timer = CompareTimes::from_names(&[&first_filename, &second_filename]);

    let data = [
        ThreadedData {
            args: args.clone(),
            filename: first_filename,
            fullpath: first_fullpath,
        },
        ThreadedData {
            args: args.clone(),
            filename: second_filename,
            fullpath: second_fullpath,
        },
    ];

    let chunks = timer.times.chunks_mut(1);
    std::thread::scope(|s| {
        for (c, d) in chunks.into_iter().zip(data.into_iter()) {
            s.spawn(move || {
                time_prog(d, c);
            });
        }
    });

    for (name, times) in timer.iter() {
        println!("Program: {} = {:?}", name, times);
    }

    println!("Averages: ");
    for (name, times) in timer.iter() {
        println!("  {}: {:?}", name, CompareTimes::average(times));
    }

    println!("StdDev: ");
    for (name, times) in timer.iter() {
        println!("  {}: {:?}", name, CompareTimes::stddev(times));
    }
}
