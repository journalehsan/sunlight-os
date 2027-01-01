fn main() {
    for line in include_str!("syscalls.tsv").lines().skip(1) {
        let mut row = line.split('\t');
        let nr = row.next().unwrap().parse().unwrap();
        let name = row.next().unwrap();
        println!("{nr} {name} {}", sunlight_compat_linux::translate_syscall(nr));
    }
}
