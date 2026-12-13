"""Additional syntax probes for compare.py --review. Includes negative tests."""


def variants():
    # Each query runs in both the direct parser and a bracketed Apex expression.
    yield 'cls', 'class A { ~ }', [
        'static {}', '{}', 'final Integer a;', 'String a{get;}', 'String a{set;get;}',
        'String a{get;get;}', 'String a{private get;protected set;}', 'Integer a{get;set;}=3;',
        'public B(){}', 'public static A(){}', 'void f();', 'void f(String... args){}',
        'void f(String x,){}', 'void f(final Integer i){}', 'void f() throws E{}',
        '<T> T f(T value){return value;}', 'public class B<T extends Account>{}', 'enum E{}',
        'enum E{A,B,}', 'interface I extends I1,I2{}', 'static class B{}',
        'public transient static Integer x;', 'String $foo;', 'Integer _x;', 'Integer café;',
        'Integer select;', 'Integer group;', 'Integer trigger;', 'Integer class;',
        'Integer boolean;', 'Integer get;', 'Integer insert;', 'Integer update;',
        'Integer date;', 'Integer new;', 'Integer switch;', 'Integer when;', 'Integer today;',
        '@Foo Integer foo;', 'Integer x,y=2;', 'String[][] names;', 'List<List<Integer>> a;',
        ';',
    ]
    yield 'cls', '~ class A{}', [
        '@Foo()', "@Foo('x')", '@Foo(false)', '@Foo(null)', "@Foo(value='x', flag=true)",
        '@Foo(flag=true flag=false)', '@A.B', "@Foo('x' 'y')", "@Foo(label='a' description='b')",
        '@Future(callout=true)', 'abstract virtual', 'inherited sharing', 'without sharing',
        'with /*c*/ sharing', 'global webservice', 'public public', 'static', 'testmethod',
        'private protected',
    ]
    yield 'trigger', 'trigger T on Account (~) {}', [
        'after insert, after insert', 'before insert,', 'before /*x*/ insert', 'after merge',
        'before upsert', 'after delete', '',
    ]
    yield 'apex', '~', [
        'if(true);', 'while(true);', 'for(;;);', 'for(;;)break;', 'for(i=0,j=1;i<2;i++,j++){}',
        'for(Integer i=0,j=1;i<2;i++){}', 'for(final Account a:accounts){}',
        'for(List<Account> batch:[SELECT Id FROM Account]){}', 'do{}while(true);', 'try{}',
        'try{}finally{}', 'try{}catch(Exception e){}', 'try{}catch(final Exception e){}',
        'try{}catch(Exception e){}finally{}', 'switch on x {}', 'switch on x {when null{}}',
        'switch on x {when else{} when 1{}}', 'switch on x {when a.b{}}',
        'switch on x {when 1+2{}}', 'switch on x {when -1,-2{}}', 'switch on x {when true{}}',
        'switch on x {when Account a{}}', 'System.runAs(user){}', 'System.runAs(user,other){}',
        'return;', 'break;', 'continue;', 'throw null;', 'throw;', '1+2;', 'x;', 'this();',
        'super();', 'merge as user a b;', 'upsert as user records Account.Id;',
        'upsert records ns.Obj__c.Field__c;', 'undelete as system records;',
        'insert as system new Account();', 'delete [SELECT Id FROM Account];',
        'update as user [SELECT Id FROM Account];', 'Database.insert(xs,AccessLevel.USER_MODE);',
        'List<Integer> a={1,2};', 'Integer a[];', 'Integer[][] a;', 'public void f(){}',
        'interface I{}', 'enum E{A}',
    ]
    yield 'apex', 'Object x=~;', [
        '1_000', '0xA', '1e3', '1.2E-3', '.5', '1.', '5D', '1f', '5L', '1.2L', '1_2.3_4', '1__2',
        '123_', '\\u0061', "'a\\nb'", "'a\\qb'", "'\\u0041'", "'\\u0XYZ'", "'a\\%b'", "'a\\_b'",
        "'a\\\\b'", "'a\nb'", "'''hello'''", "'''\nhello\n'''", 'new List<Integer>{}',
        'new List<Integer>{1,}', "new Map<String,Integer>{'x'=>1,}",
        "new Account(Name='x',Phone='y')", "new Account(Name='x',)", 'new Integer[3]',
        'new Integer[2][3]', 'new Integer[]{1,2}', 'new Integer[][]{{1}}',
        'new List<Integer>(3)', 'a?.b?.c', 'a?.b[0]', 'a?[0]', 'a?.[0]', 'a?.b()', 'a?.b=2',
        'a??=b', 'a instanceof List<String>', 'a instanceof String[]', 'a instanceof Account a',
        'a < > b', 'a ! = b', 'a > > b', 'a > = b', 'a === b', 'a !== b', 'a^b', 'a%3', 'a*b+c',
        'a?b:c?d:e', 'a??b?c:d', 'a?b:c??d', 'a=b=c', '(Integer)-1', 'a++ + ++b', '++a++',
        'Account.class', 'List<String>.class', 'Integer[].class', 'java:java.lang.String.class',
        'Package.Version.CURRENT', 'Package.Version.1.0', 'System.Label.Test', 'Trigger.new[0]',
        'new Map<Id,Account>([SELECT Id FROM Account])',
    ]
    yield 'soql', 'SELECT ~ FROM Account', [
        'Id,', 'Id AS k', 'COUNT() total', 'COUNT(Id) total', 'COUNT_DISTINCT(Name)',
        'count(),Name', 'MAX(convertCurrency(Amount)) total', 'MAX(AVG(SUM(Amount)))',
        'FIELDS(ALL)', 'FIELDS(CUSTOM) fields', 'TYPEOF What END',
        'TYPEOF What WHEN Account THEN Name END what', 'FORMAT(Amount) amount',
        "DISTANCE(Location__c,GEOLOCATION(1,2),'mi') d", "DISTANCE(Location__c,:point,'km')",
        'DISTANCE(Location__c,GEOLOCATION(:lat,:lon),:unit)', 'toLabel(Name)', 'foo()',
        'foo(Id,Name)', "foo('x')", 'a.b.c',
        '(SELECT Id FROM Contacts LIMIT 2 OFFSET 1) children',
        '(SELECT Id FROM Contacts SET OPTIONS :opts)', '(SELECT Id FROM Contacts ALL ROWS)',
        '(SELECT Id FROM Contacts FOR UPDATE)', 'Id /*note*/,Name',
    ]
    yield 'soql', 'SELECT Id FROM Account WHERE ~', [
        'Id=:ids[0]', 'Id=:getId()', 'Id=:obj?.owner', 'Id=:a+b', 'Id=:(a+b)',
        "Name LIKE :prefix+'%'", 'Id IN :myMap.keySet()', 'Id IN (:one,:two)', 'Id IN ()',
        'Id IN (SELECT Id,Name FROM Contact)',
        'Id IN (SELECT Id FROM Contact ORDER BY Id LIMIT 1)', "Name NOT LIKE 'x'",
        "NOT Name LIKE 'x'", "NOT (Name='x' OR Name='y')", 'A=1 AND NOT B=2',
        'A=1 OR B=2 AND C=3', 'A=B', 'A!=B', 'A==1', 'A <> 1', 'A > :min AND B < :max',
        "A INCLUDES ('x;y')", 'A INCLUDES :vals', "A INCLUDES ('x',:v)", "A EXCLUDES ('x')",
        'A IN (1,2,3)', 'A IN (true,null)', "A IN ('x',)", 'A+B-C>2', 'A+B=C', 'A-B>1', 'A*B>1',
        'FORMULA(:expr)=true', "FORMULA('a')>0",
        "DISTANCE(Location__c,GEOLOCATION(-1.3,2),'mi')<5",
    ]
    yield 'soql', 'SELECT Id FROM Account WHERE Val = ~', [
        '1e3', '.5', '1.', '+5', '-2', '-1.0', '1_000', 'USD100', 'USD-100', 'USD12.34',
        'usd1.00', '2024-02-31', '2024-01-01T00:00:00Z', '2024-01-01T00:00:00.1234Z', '12:34:56',
        '12:34:56.0Z', '12:34:56+0100', '12:34:56.000+01:00', '24:00:00Z', 'YESTERDAY',
        'LAST_90_DAYS', 'LAST_N_DAYS:2', 'N_DAYS_AGO:5', 'MY_DATE:5', 'my_date', 'true', 'null',
        ':obj.value',
    ]
    yield 'soql', 'SELECT Id FROM Account ~', [
        'a USING SCOPE mine', 'USING SCOPE MyScope', 'USING SCOPE Everything',
        'USING ListView=Recent', "USING ListView(id='abc')", 'USING Foo=bar', 'USING Foo(x=y)',
        "USING LOOKUP OwnerId BIND Name='A' WHERE Id!=null", 'USING SCOPE mine WHERE x=1',
        'USING SCOPE mine,Contact c', 'WITH Foo=true', 'WITH Foo=123', "WITH Foo.Bar='x'",
        "WITH Foo IN ('x','y')", 'WITH Foo(x=:arg)', "WITH Foo(x=1,y='s')", 'WITH Foo()',
        'WITH USER_MODE WITH SECURITY_ENFORCED',
        'WITH DATA CATEGORY Geography__c AT (USA__c,Canada__c)',
        'WITH DATA CATEGORY Geography__c AT USA__c WITH USER_MODE', 'WITH UserId=:userId',
        'WITH RecordVisibilityContext(maxDescriptorPerRecord=5)', 'WITH Division=:div',
        'GROUP BY CUBE(Name,Id)', 'GROUP BY ROLLUP(Name,Id)', 'GROUP BY Name HAVING COUNT(Id)>1',
        'GROUP BY Name HAVING COUNT()>1', 'ORDER BY Name NULLS LAST',
        "ORDER BY DISTANCE(Location__c,GEOLOCATION(1,2),'mi') ASC", 'LIMIT -1',
        'LIMIT :limits.getMax()', 'OFFSET 3', "BIND Owner.Name='Ada'", 'BIND Name=:name',
        'FOR VIEW,REFERENCE', 'FOR VIEW FOR REFERENCE', 'FOR UPDATE ALL ROWS',
        'ALL ROWS FOR UPDATE', 'UPDATE TRACKING,VIEWSTAT', 'UPDATE Foo', 'FOR Foo',
        'SET Foo :opts', 'SET OPTIONS :builder.build()', 'SET OPTIONS :obj.opts',
        'SET OPTIONS :opts FOR UPDATE', 'SET OPTIONS :opts ALL ROWS',
        'FOR UPDATE SET OPTIONS :opts', "SET OPTIONS (dataspace='x')", 'ALL ROWS', ';',
    ]
    yield 'sosl', "FIND 'Ada' ~", [
        'IN SIDEBAR FIELDS', 'IN ALL FIELDS', 'IN EMAIL FIELDS', 'IN CUSTOM FIELDS',
        'RETURNING Account', 'RETURNING Account()',
        'RETURNING Account(Id,Name) RETURNING Contact(Id)', 'RETURNING Account(Id),Contact(Id)',
        'RETURNING Account(Name n)', 'RETURNING Account(FIELDS(ALL))',
        'RETURNING Account(Id WHERE Id IN :ids LIMIT :n)', 'RETURNING Account(Id OFFSET 1)',
        "RETURNING Account(Id BIND Name='x')", 'RETURNING ns.Account(Id)', 'WITH DIVISION=:div',
        "WITH NETWORK IN ('a','b')", 'WITH NETWORK=:net', 'WITH NETWORK=null',
        'WITH PricebookId=:pb', 'WITH PricebookId IN :pbs', 'WITH PricebookId=null',
        'WITH SNIPPET', 'WITH SNIPPET(target_length=50)', 'WITH HIGHLIGHT WITH SNIPPET',
        'WITH SPELL_CORRECTION=false', "WITH METADATA='LABELS'", 'WITH Foo=true',
        "WITH Foo IN ('x','y')", 'WITH Foo=3', 'WITH Foo(a=1,b=2)', 'WITH Foo=:arg',
        'USING PHRASE SEARCH', 'USING ADVANCED SEARCH', 'USING Foo SEARCH', 'LIMIT :maxRows',
        'LIMIT 2 OFFSET 1', 'UPDATE TRACKING', 'UPDATE VIEWSTAT',
        'LIMIT 10 UPDATE TRACKING,VIEWSTAT',
    ]


WORDS = """
abstract activate and any array as asc autonomous begin bigdecimal blob break bulk by byte
case cast catch char class collect commit const continue convertcurrency default delete desc
do else end enum exception exit export extends false final finally float for from future
global goto group having hint if implements import in inner insert instanceof interface into
int join last like limit list long loop map merge new next not null nulls number object of on
or outer override package parallel pragma private protected public retrieve return returning
rollback rollbackonly savepoint search select set sharing short sort static super switch
synchronized system testmethod then this throw transaction transient trigger true try type
typeof undelete update upsert using view virtual webservice when where while with without
yesterday today tomorrow get put name id user account find formula offset options before after
inherited user_mode system_mode fields distance geolocation cube rollup count format
convertTimezone calendar_year currency label scope lookup reference tracking data division
userid security_enforced recordvisibilitycontext pricebookid network snippet highlight
metadata custom all standard
""".split()

CONTEXTS = [
    'class A { Integer %s; }',
    'class A { void %s(){} }',
    'class A { void f(){ Object x = a.%s; } }',
    'class A { void f(){ a.%s(); } }',
    'SELECT %s FROM Account',
    'SELECT Id FROM %s',
    'SELECT Id FROM Account WHERE %s = 1',
]

EXPRESSIONS = [
    '(a) - b', '(a) + b', '(Integer) -1', '(Integer) +1',
    '(Integer) a+b', '(a.b) - c', '(a*b) - c', 'a == b < c',
    'a < b == c', 'a == b instanceof C', 'a instanceof C == b', 'a ? b : c ?? d',
    'a ?? b ? c : d', 'a ?? b ?? c', 'a=b=c', 'a = b ? c : d',
    'a ? b : c = d', 'a?.b.c()', 'a.b?.c().d', 'a | b ^ c & d',
    'a++ + ++b', '- -x', '+ +x', '- --x',
    '+ ++x', '! !b', '~ ~a', 'a + -b',
    '(a) > b', '(a) >> b', '(a) < b', 'a << b + c',
    'a || b && c', 'a == b != c', 'a!=b>=c', 'a < b < c',
    'a?.b ?? c?.d', 'a??b??c??d',
]


def cases(group):
    if group == "syntax":
        for ext, template, values in variants():
            for value in values:
                src = template.replace("~", value)
                yield src, ext, src
                if ext in {"soql", "sosl"}:
                    embedded = f"Object rows=[{src}];"
                    yield embedded, "apex", embedded
    elif group == "names":
        for template in CONTEXTS:
            ext = "cls" if template.startswith("class") else "soql"
            for word in WORDS:
                src = template % word
                yield src, ext, src
    elif group == "edges":
        for value in EXPRESSIONS:
            src = f"return {value};"
            yield src, "apex", src
        for tail in [
            "GROUP /*c*/ BY Id", "ORDER /*c*/ BY Id", "WHERE Id NOT /*c*/ IN :ids",
            "ALL /*c*/ ROWS", "ORDER BY Id NULLS /*c*/ LAST", "FOR /*c*/ UPDATE",
        ]:
            src = f"SELECT Id FROM Account {tail}"
            yield src, "soql", src
    elif group == "expanded":
        from expanded import expanded
        yield from expanded(WORDS)
    elif group == "boundaries":
        from expanded import boundaries
        for ext, src in dict.fromkeys(boundaries()):
            yield src, ext, src
