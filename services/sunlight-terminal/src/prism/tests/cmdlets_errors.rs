use super::*;
#[test]
fn errors() {
    let f = Fixture::new();
    for (line,msg) in [
("Get-Item -Bogus","Get-Item: A parameter cannot be found that matches parameter name 'Bogus'."),
("Get-Item","Get-Item: Cannot process command because of one or more missing mandatory parameters: Path."),
("cat missing","Get-Content: Cannot find path '/missing' because it does not exist."),
("Resolve-Path '*.txt'","Resolve-Path: Cannot find path '/*.txt' because it does not exist.")]{
assert_eq!(f.run(&[line,"$?","echo $?"]),format!("{msg}\nFalse\nTrue\n"));
}
}
