"""Cross-context Jorje probes. Includes deliberately invalid syntax."""


def variants(words):
    words = words + ['bind', 'category', 'excludes', 'includes', 'java', 'order', 'runas', 'viewstat']
    for ext, templates in {
        'cls': ['class %s {}', 'class C { void f(String %s){} }', 'enum E { %s }'],
        'apex': ['return %s;', 'return %s();', 'return new %s();', 'return %s.class;'],
        'soql': [
            'SELECT a.%s FROM Account a', 'SELECT Id %s FROM Account', 'SELECT Id FROM Account %s',
            'SELECT Id FROM Account ORDER BY %s',
        ],
        'sosl': ["FIND 'x' RETURNING %s(Id)", "FIND 'x' RETURNING Account(%s)"],
    }.items():
        for template in templates:
            for word in words:
                yield ext, template % word

    for src in [
        r"String s='a\sb';", r"String s='a\Sb';", r"String s='a\u0020b';",
        "String s='''\na\\s\n''';", 'Integer n=-2147483648;', 'Long n=-9223372036854775808L;',
        'Integer n=2147483647;', 'Long n=9223372036854775807L;', 'Long n=9223372036854775808L;',
        'return new Integer[2][3];', 'return new Integer[5][][];', 'return new Integer[][]{1,2};',
        'return new Integer[rows.size()][cols+1];', 'return new Integer[2][3][4];',
    ]:
        yield 'apex', src
    for op in ['=', 'LIKE']:
        for esc in ['_', '%', 's', 'q', 'u1234']:
            yield 'soql', f"SELECT Id FROM Account WHERE Name {op} 'a\\{esc}b'"
    yield 'cls', r"class C { String s='a\sb'; }"
    yield 'cls', '@IsTest class T { @IsTest static void f() { User u=new User(); System.runAs(u){} } }'

    for left in ['a', 'a.b', 'f()', 'a[0]', '(a)', 'a?.b', 'new C()', '1', 'null', 'this']:
        for op in ['=', '+=', '-=', '*=', '/=', '&=', '|=', '^=', '<<=', '>>=', '>>>=']:
            yield 'apex', f'{left} {op} b;'
        for op in ['++', '--', '+', '-', '!', '~']:
            yield 'apex', f'return {op}{left};'
    for a in ['+', '-', '++', '--', '~', '!']:
        for b in ['+', '-', '++', '--', '~', '!']:
            for sep in [' ', '/*c*/', '\n']:
                yield 'apex', f'return {a}{sep}{b}x;'
    for value in [
        '0L', '01', '1.0D', '1.2d', '5l', '0.0e0', '1e-2', '1.0f', '.5d', '2_3L', '2147483648',
        '999999999999999999999999L', 'new Integer[1][]', 'new Integer[][1]',
        'new Map<String,Integer>{}', 'new Set<Integer>{1,2,}', 'a?.b?.c[0]', 'a?.b().c', 'a?.b++',
        'a?.b += 1', 'x?.class', 'new A().class', 'a.class.getName()', 'Package.Version.1.2.3.4',
        'a.<T>f()', 'f(a,)', 'new A(){ }', 'Package.Version.Request', 'Package.Version.1.2.3',
    ]:
        yield 'apex', f'return {value};'
    for esc in list('abcdefghijklmnopqrstuvwxyz0123456789') + [
        '%', '_', '"', 'u0000', 'uD800', 'u123',
    ]:
        yield 'apex', f"return 'x\\{esc}';"
        yield 'soql', f"SELECT Id FROM A WHERE Name LIKE 'x\\{esc}'"
    for member in [
        'A() { this(); super(); }', 'A(){ log(); this(); }', 'void f(){ super(); }',
        'void f(String... x, Integer y){}', 'void f(Integer... a, String... b){}',
        'void f(String /*c*/ ... names){}', 'Integer x {get; set; get;}', 'Integer x {}',
        'Integer x,y {get;set;}', 'Integer f()[] {}', 'public {}', 'static static {}',
        '@A(a=1) Integer x;', '@A(a=-1) Integer x;', '@A(a=Foo.class) Integer x;',
        '@A(a=true,b=false) Integer x;', '@A(a=Foo.Bar) Integer x;',
    ]:
        yield 'cls', 'class A { ' + member + ' }'
    for stmt in [
        'break label;', 'continue label;', 'do f(); while(true);', 'if(x){}else;',
        'for(i=0,j=0;i<1;i++){}', 'for(Integer i:xs);', 'try{}catch(E e){}catch(F f){}',
        'System . runAs(u){}', 'System/*c*/.runAs(u){}', 'System.runAs(){}',
        'switch on x {when else{} when else{}}', 'switch on x {when 1, null {}}',
        'switch on x {when String s, Integer i {}}', 'switch on x {when (1) {}}',
    ]:
        yield 'apex', stmt
    for verb in ['insert', 'update', 'delete', 'undelete', 'upsert', 'merge']:
        for mode in ['', 'as user ', 'as system ', 'as admin ', 'as /*c*/ user ']:
            for args in ['rows', 'rows Id', 'rows A.Key__c', 'a b', 'f()', 'a ? b : c']:
                yield 'apex', f'{verb} {mode}{args};'
    for clause in [
        'WHERE Id=:x', 'WITH USER_MODE', 'WITH SECURITY_ENFORCED', 'WITH SYSTEM_MODE',
        'WITH DATA CATEGORY Geo AT US', 'GROUP BY Name', 'HAVING COUNT(Id)>1', 'ORDER BY Name',
        'LIMIT 1', 'OFFSET 2', 'FOR VIEW', 'FOR REFERENCE', 'FOR UPDATE', 'UPDATE TRACKING',
        'ALL ROWS', 'SET OPTIONS :opts', 'USING SCOPE mine', 'BIND Name=:name',
    ]:
        for other in [
            '', 'WHERE Name=:n', 'WITH USER_MODE', 'LIMIT 2', 'OFFSET 1', 'FOR UPDATE', 'ALL ROWS',
            'SET OPTIONS :opts',
        ]:
            yield 'soql', f'SELECT Id FROM A {clause} {other}'.rstrip()
        yield 'soql', f'SELECT (SELECT Id FROM B {clause}) FROM A'
        yield 'soql', f'SELECT Id FROM A WHERE Id IN (SELECT Id FROM B {clause})'
        yield 'sosl', f"FIND 'x' RETURNING A(Id {clause})"
    for bind in [
        'a', 'a.b', 'a?.b', 'a[0]', 'a.get(0)', 'a ?? b', 'a ? b : c', '(Id)x', 'a+b',
        'new Set<Id>{x}', 'new List<Id>()', 'new Integer[1]', '1', 'null', 'true', "'x'", 'a++',
        'a=b', 'a==b', 'a && b', '[SELECT Id FROM A].Id',
    ]:
        for template in [
            'SELECT Id FROM A WHERE Id=:%s', 'SELECT Id FROM A LIMIT :%s',
            'SELECT Id FROM A SET OPTIONS :%s', 'FIND :%s RETURNING A(Id)',
        ]:
            yield ('sosl' if template.startswith('FIND') else 'soql'), template % bind
    for year in ['0000', '0001', '0100', '0999', '1000', '4999', '5000', '9999']:
        for suffix in ['', 'T00:00:00Z']:
            yield 'soql', f'SELECT Id FROM A WHERE Val={year}-01-01{suffix}'
    for width in range(12):
        fraction = '.' + '12345678901'[:width] if width else ''
        for zone in ['Z', '+01:00', '-0800', '+2400', '']:
            for date in ['', '2024-01-01T']:
                query = f'SELECT Id FROM A WHERE Val={date}12:34:56{fraction}{zone}'
                yield 'soql', query
                yield 'apex', f'return [{query}];'
    for val in [
        '2024-00-00', '2024-13-32', '2024-1-1', '0001-01-01', '23:59:59', '23:59:59.1',
        '23:59:59.1234Z', '23:59:59-08', '12:00:00+99:99', '2024-01-01T12:00:00',
        '2024-01-01T12:00:00.123+01:30', 'USD1.0', 'LAST_N_DAYS:0', 'LAST_N_DAYS:-1',
        'N_MONTHS_AGO:12', 'TODAY:1',
    ]:
        yield 'soql', f'SELECT Id FROM A WHERE Val={val}'
    for expr in [
        'COUNT()', 'SUM(Amount)', 'MAX(CALENDAR_YEAR(CreatedDate))', 'FIELDS(ALL)', 'toLabel(Name)',
        'TYPEOF What WHEN A THEN Id ELSE Name END', '(SELECT Id FROM B)',
        'FORMAT(convertCurrency(Amount))',
    ]:
        for alias in ['', ' a', ' AS a', ' /*c*/ alias']:
            yield 'soql', f'SELECT {expr}{alias} FROM A'
            yield 'sosl', f"FIND 'x' RETURNING A({expr}{alias})"
    for key in [
        'NETWORK', 'PricebookId', 'METADATA', 'SNIPPET', 'DIVISION', 'HIGHLIGHT',
        'SPELL_CORRECTION', 'CUSTOM',
    ]:
        for value in ['', "='abc'", '=null', '=false', '=:v', " IN ('a','b')", '(n=2)']:
            yield 'sosl', f"FIND 'x' WITH {key}{value}"


def expanded(words):
    seen = set()
    for ext, src in variants(words):
        if (ext, src) in seen:
            continue
        seen.add((ext, src))
        yield src, ext, src
        if ext in {'soql', 'sosl'}:
            embedded = f'Object rows=[{src}];'
            yield embedded, 'apex', embedded


def boundaries():
    for stmt in [
        'return System . runAs(u);', 'Object x=System . runAs(u);', 'System . runAs(u);',
        'System.runAsUser(u);', 'System.runAs(u){}',
    ]:
        yield 'cls', 'class C { Object f(){ ' + stmt + ' } }'
    for lhs in ['System', 'system', 'SYSTEM', 'obj.System', 'System.System', 'other']:
        for rhs in ['runAs', 'RUNAS', 'runAsUser', 'runAsExtra', 'runAs2', 'runAs_', 'runAs__c']:
            for sep in [' . ', '. ', ' .', '.', '/*x*/.', '.\n']:
                for tmpl in ['return %s(u);', '%s(u);', 'return %s;', '%s(u){}', 'Object x=%s(u);']:
                    yield 'apex', tmpl % (lhs + sep + rhs)
    for s in [
        '(a) + b', 'a + +b', 'a - -b', 'a + ++b', 'a - --b', '++a + +b', '- -x', '+ +x',
        'a++ + ++b', 'a-- - --b', 'a?.b ?? c', 'a?.b?.c', 'a ? b : c', 'a < b > c', 'a > b >> c',
        'a < b && c > d', '(Integer) -x', 'a.b.c()', 'a[0].x', 'a instanceof B', 'System.debug(x)',
        'new List<List<String>>()', 'new List<Integer>{1,2}', "new Map<String,Integer>{'a'=>2}",
    ]:
        for i in range(1, len(s)):
            for gap in ['/*x*/', ' //x\n', '\t']:
                yield 'apex', 'return ' + s[:i] + gap + s[i:] + ';'
    for ext, s in [
        (
            'soql',
            'SELECT Id, Name FROM Account WHERE Id IN :ids ORDER BY Name NULLS FIRST LIMIT 4 FOR UPDATE',
        ),
        (
            'sosl',
            "FIND 'test' IN ALL FIELDS RETURNING Account(Id,Name ORDER BY Name LIMIT 5) WITH HIGHLIGHT",
        ),
        ('cls', 'public with sharing class C { @AuraEnabled public static void f(String x) {} }'),
        (
            'trigger',
            'trigger T on Account(before insert, after update) { System.debug(Trigger.new); }',
        ),
    ]:
        for i, c in enumerate(s):
            if c == ' ':
                for gap in ['/*x*/', ' //x\n', '\r', '\t']:
                    yield ext, s[:i] + gap + s[i + 1 :]
